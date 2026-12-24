// SPDX-License-Identifier: MIT
'use strict';
const $ = id => document.getElementById(id);
const video = $('viewer'), player = document.querySelector('.player');
const utf8 = new TextEncoder();
let tapes = [], tape, source, pending, wasm;

async function loadSearch() {
  try {
    const response = await fetch('/catalog.wasm');
    if (!response.ok) return;
    const {instance} = await WebAssembly.instantiate(await response.arrayBuffer());
    wasm = instance.exports;
  } catch { /* The library is still searchable without WebAssembly. */ }
}

function matches(title, query) {
  if (!query) return true;
  if (wasm) {
    try {
      const t = utf8.encode(title), q = utf8.encode(query);
      if (t.length + q.length <= 4096) {
        const ptr = wasm.buffer();
        const bytes = new Uint8Array(wasm.memory.buffer, ptr, t.length + q.length);
        bytes.set(t);
        bytes.set(q, t.length);
        return wasm.matches(t.length, q.length) === 1;
      }
    } catch { wasm = null; }
  }
  return title.toLowerCase().includes(query.toLowerCase());
}

function validFile(item) {
  return typeof item?.file === 'string' && /^[a-z0-9_-]+\.[a-z0-9]+$/i.test(item.file) &&
    Number.isSafeInteger(item.bytes) && item.bytes >= 0 && /^[a-f0-9]{64}$/i.test(item.sha256);
}
function validTape(item) {
  const q = item?.queue;
  if (q !== undefined && !(Number.isSafeInteger(q?.start_seconds) && q.start_seconds >= 0 &&
      (q.seconds === 'end' || (Number.isSafeInteger(q.seconds) && q.seconds > 0)))) return false;
  return /^[a-f0-9]{64}$/i.test(item?.id) && typeof item.title === 'string' &&
    validFile(item.master) && Array.isArray(item.variants) && item.variants.every(validFile);
}
function size(bytes) {
  const unit = Math.min(4, Math.floor(Math.log2(Math.max(bytes, 1)) / 10));
  return (bytes / 1024 ** unit).toFixed(unit ? 1 : 0) + ' ' + ['B','KiB','MiB','GiB','TiB'][unit];
}
function notice(message) {
  $('notice').hidden = !message;
  $('notice').textContent = message;
}
function clock(seconds) {
  const s = Math.floor(seconds);
  return Math.floor(s / 60) + ':' + String(s % 60).padStart(2, '0');
}
function stats() {
  const info = [size(source.bytes)];
  if (video.readyState && video.videoWidth) info.push(video.videoWidth + ' × ' + video.videoHeight);
  if (Number.isFinite(video.duration)) info.push(clock(video.duration));
  if (source !== tape.master && tape.master.bytes) {
    const pct = Math.round(source.bytes / tape.master.bytes * 100);
    info.push(pct + '% of master size');
  }
  $('stats').textContent = info.join(' · ');
}

// Queue encodes start at zero while the source retains its original timeline.
// Keep the time relative to the excerpt through rapid changes of source.
function load(file, keepTime = true) {
  if (!file || (file === source && !video.error)) return;
  const cue = f => f === tape.master && tape.queue ? tape.queue.start_seconds : 0;
  const next = keepTime ? {
    time: pending?.time ?? (video.currentTime - cue(source)),
    playing: pending?.playing ?? (!video.paused && !video.ended)
  } : {time: 0, playing: false};
  const outside = tape.queue && (next.time < 0 ||
    (tape.queue.seconds !== 'end' && next.time >= tape.queue.seconds));
  if (outside) {
    next.time = 0;
    next.playing = false;
  }
  pending = next;
  source = file;
  video.pause();
  notice(outside ? 'Outside the encoded excerpt. Paused at the start of the excerpt.' : '');
  const isB = file !== tape.master;
  player.classList.toggle('show-b', isB);
  $('master').setAttribute('aria-pressed', String(!isB));
  $('variant').setAttribute('aria-pressed', String(isB));
  $('side').textContent = isB ? 'B · Variant ' + (tape.variants.indexOf(file) + 1) : 'A · Master';
  showExperiment();
  const url = '/media/' + tape.id + '/' + encodeURIComponent(file.file);
  $('file').href = url;
  $('file').download = file.file;
  $('file').textContent = file.file;
  $('file').setAttribute('aria-label', 'Download ' + file.file);
  $('hash').textContent = file.sha256;
  $('bytes').textContent = file.bytes.toLocaleString() + ' bytes';
  $('stats').textContent = size(file.bytes);
  video.onloadedmetadata = () => {
    if (pending !== next || video.currentSrc !== video.src || !video.readyState) return;
    pending = null;
    stats();
    let target = cue(file) + next.time;
    if (target >= video.duration) {
      video.pause();
      if (cue(file) >= video.duration) {
        notice('The excerpt starts beyond the end of this recording. Paused at 0:00.');
        return;
      }
      target = cue(file);
      notice('This cut ends earlier. Paused at ' + clock(target) + '.');
    }
    if (target) {
      try { video.currentTime = target; }
      catch {
        video.pause();
        notice('This cut could not seek to ' + clock(target) + '. Check its playback time.');
      }
    }
  };
  video.onerror = () => {
    if (!video.error) return;
    pending = null;
    notice('This browser could not play this file. Try another version or download it below.');
  };
  video.src = url;
  if (next.playing) video.play().catch(error => {
    if (file === source && !video.error && error.name !== 'AbortError') {
      if (pending === next) next.playing = false;
      notice('Press Play to resume this cut.');
    }
  });
}

// Fetch only the open variant's review details. The immutable tape ID and B
// track stay the same while flipping to A, including both review selections.
let activeReview;

function reviewStatus(message = '') {
  $('review-status').hidden = !message;
  $('review-status').textContent = message;
}

async function copyCommand(code, status) {
  const command = code.textContent;
  if (!command) return;
  status.textContent = '';
  try {
    await navigator.clipboard.writeText(command);
    if (code.textContent === command) status.textContent = 'Copied';
  } catch {
    if (code.textContent !== command) return;
    const selection = window.getSelection();
    const range = document.createRange();
    range.selectNodeContents(code);
    selection.removeAllRanges();
    selection.addRange(range);
    status.textContent = 'Command selected. Use Copy on your device.';
  }
}

function exportPair(context, review, number) {
  const {tapeId, track, past} = context;
  const available = !past.length || !!review?.summary;
  $('export-pair').hidden = !available;
  $('export-guide').hidden = !available && $('replay').hidden;
  $('pair-status').textContent = '';
  $('open-pair').textContent = '';
  $('export-hint').textContent = '';
  if (!available) return;
  const prior = review && number < past.length;
  const folder = 'review-' + track.id + (prior ? '-r' + number + '-' + review.review_id.slice(0,12) : '');
  const target = review ? 'review ' + number : 'this pair';
  $('export-hint').textContent = 'Export ' + target + ', then open the folder in VideoBench.';
  $('open-pair').textContent = 'tapedeck open LIBRARY ' + tapeId + ' ' + track.id + ' ' + folder +
    (review ? ' --review ' + review.review_id : '');
}

function flags(summary) {
  if (!summary.samples) return 'Preview not run';
  const notes = [];
  for (const flag of ['skipped','partial','truncated']) {
    const sides = ['A','B'].filter((_,i) => summary[flag][i]);
    if (sides.length) notes.push(sides.join('/') + ' ' + flag);
  }
  if (summary.seek) notes.push('Seek used');
  return notes.join(' · ') || 'None';
}

function reviewTable(reviews, selected, compare) {
  const columns = [reviews[selected], reviews[compare]].filter(Boolean);
  $('chosen-label').textContent = 'Review ' + (selected + 1);
  $('other-label').hidden = columns.length < 2;
  $('other-label').textContent = columns.length > 1 ? 'Review ' + (compare + 1) : '';
  $('evidence').replaceChildren();
  function row(label, value) {
    const tr = $('evidence').insertRow();
    const th = document.createElement('th');
    th.scope = 'row';
    th.textContent = label;
    tr.append(th);
    for (const review of columns) {
      const cell = tr.insertCell();
      cell.textContent = review.summary ? value(review.summary, review) : '—';
    }
    return tr;
  }
  const seconds = ms => (ms / 1000).toFixed(3) + ' s';
  row('Preview pairs', (s,review) => s.samples ? review.pairs : '—');
  row('Samples A', s => s.samples?.[0] ?? '—');
  row('Samples B', s => s.samples?.[1] ?? '—');
  row('Cue A', s => seconds(s.start_ms[0]));
  row('Cue B', s => seconds(s.start_ms[1]));
  row('Length', s => s.length_ms == null ? 'To end' : seconds(s.length_ms));
  const warnings = row('Flags', flags);
  columns.forEach((review,i) => {
    const cell = warnings.cells[i+1];
    if (!review.summary) cell.textContent = 'Unavailable';
    if (cell.textContent !== 'None') cell.className = 'warning';
  });
  if (columns.some(r => r.summary?.vmaf)) {
    const offline = (label, value) => row(label, s => s.vmaf ? value(s.vmaf) : '—');
    offline('Offline VMAF', v => 'Full files · ' + v.target.join(' × '));
    offline('Signal', v => {
      if (v.signal === 'hlg-code-values') return 'HLG code values · diagnostic only';
      const assumed = ['A','B'].filter((_,i) => v.assumed709[i]);
      return 'BT.709' + (assumed.length ? ' · assumed for ' + assumed.join('/') : '');
    });
    offline('Frames A / B', v => v.counts.join(' / '));
    offline('Scored frames', v => v.scored);
    for (const [key,label] of [['neg','NEG'],['v1','v1'],['legacy','legacy']]) {
      offline('VMAF ' + label, v => (v.mean_milli[key] / 1000).toFixed(3));
    }
  }
}

function reviewLabel({label,past}, index, summary) {
  if (!past.length) return label + ' · No review yet';
  const count = past[index].pairs;
  const pairs = summary === undefined ? 'Loading review…' : !summary ? 'Unavailable' :
    summary.samples ? count + (count === 1 ? ' saved pair' : ' saved pairs') : 'Full-file VMAF';
  const position = index === past.length - 1 ? 'Latest' : 'Review ' + (index + 1);
  return label + ' · ' + pairs + (past.length > 1 ? ' · ' + position + ' of ' + past.length : '');
}

function installReviews(context, reviews) {
  const latest = reviews.length - 1;
  let selected = latest, compare = latest - 1;
  $('review-pickers').hidden = !latest;
  for (const id of ['review','compare']) {
    $(id).replaceChildren(...reviews.map((row,i) => {
      const label = 'Review ' + (i+1) + (i === latest ? ' · Latest' : '') + (!row.summary ? ' · Unavailable' : '');
      return new Option(label,row.review_id);
    }).reverse());
  }
  function update() {
    const review = reviews[selected];
    $('review').value = review.review_id;
    if (latest) $('compare').value = reviews[compare].review_id;
    reviewStatus(review.summary ? '' : 'The selected review could not be verified. Export is unavailable.');
    $('summary').textContent = reviewLabel(context, selected, review.summary ?? null);
    reviewTable(reviews, selected, compare);
    exportPair(context, review, selected + 1);
  }
  // Choosing the other side swaps columns instead of comparing a review to itself.
  $('review').onchange = () => {
    const next = latest - $('review').selectedIndex;
    if (next === compare) compare = selected;
    selected = next;
    update();
  };
  $('compare').onchange = () => {
    const next = latest - $('compare').selectedIndex;
    if (next === selected) selected = compare;
    compare = next;
    update();
  };
  update();
  $('reviews').hidden = false;
}

async function loadReviews() {
  const context = activeReview;
  if (!context?.past.length || context.request || !$('experiment').open) return;
  const {tapeId, track, past} = context;
  context.request = new AbortController();
  $('retry-reviews').hidden = true;
  reviewStatus('Loading saved reviews…');
  try {
    const response = await fetch('/api/reviews/' + tapeId + '/' + track.id,
      {cache:'no-store', signal:context.request.signal});
    if (!response.ok) throw Error();
    const reviews = await response.json();
    if (context !== activeReview) return;
    if (!Array.isArray(reviews) || reviews.length !== past.length ||
        !reviews.every((r,i) => r.variant === track.id && r.parent === past[i].parent && r.pairs === past[i].pairs &&
          typeof r.review_id === 'string' && /^[0-9a-f]{64}$/.test(r.review_id))) throw Error();
    installReviews(context, reviews);
  } catch {
    if (context !== activeReview) return;
    context.request = null;
    reviewStatus('Cannot load saved reviews. Export is unavailable.');
    $('retry-reviews').hidden = false;
  }
}

function clearReviews() {
  activeReview?.request?.abort();
  activeReview = null;
  $('reviews').hidden = $('retry-reviews').hidden = $('export-pair').hidden = $('replay').hidden = true;
  $('export-guide').hidden = true;
  $('pair-status').textContent = $('recipe-status').textContent = '';
  $('replay-command').textContent = $('replay-option').textContent = '';
  $('review').onchange = $('compare').onchange = null;
  for (const id of ['summary','review','compare','evidence','chosen-label','other-label','record','export-hint','open-pair']) {
    $(id).replaceChildren();
  }
  reviewStatus();
}

function showExperiment() {
  const i = $('variants').selectedIndex;
  const experiment = tape.experiment;
  const track = experiment?.tracks[i];
  if (track && track === activeReview?.track) return;
  clearReviews();
  $('experiment').hidden = !track || !/^VB[0-9]+$/.test(track.id);
  if ($('experiment').hidden) return;
  const recipe = experiment.recipe?.variants[i];
  const past = experiment.history.filter(e => e.variant === track.id);
  const rate = recipe && (recipe.crf != null ? 'CRF ' + recipe.crf : recipe.bitrate_kbps + ' kb/s');
  const label = [track.id, rate].filter(Boolean).join(' · ');
  activeReview = {tapeId:tape.id, track, label, past};
  $('summary').textContent = reviewLabel(activeReview, past.length - 1);
  function line(key, value) {
    const term = document.createElement('dt'), detail = document.createElement('dd');
    term.textContent = key;
    detail.textContent = value;
    $('record').append(term, detail);
  }
  if (recipe) {
    $('replay').hidden = $('export-guide').hidden = false;
    $('replay-option').textContent = '--variant ' + track.id;
    $('replay-command').textContent = 'tapedeck recipe LIBRARY ' + tape.id + ' replay-' + track.id + ' --variant ' + track.id;
    line('Recipe', [recipe.codec || 'libx264', recipe.preset, rate, recipe.pixel_format || 'yuv420p',
      recipe.fps && recipe.fps + ' fps', recipe.max_gop && 'GOP ≤ ' + recipe.max_gop,
      recipe.max_b_frames != null && 'B ≤ ' + recipe.max_b_frames,
      recipe.audio_kbps ? 'AAC ' + recipe.audio_kbps + ' kb/s' : 'Video only'].filter(Boolean).join(' · '));
  }
  const info = [track.codec, track.width && track.height && track.width + ' × ' + track.height,
    track.frames && track.frames + ' frames', track.elapsed_ms != null && track.elapsed_ms + ' ms',
    track.attempts && track.attempts + (track.attempts === 1 ? ' attempt' : ' attempts')].filter(Boolean);
  if (info.length) line('Worker', info.join(' · '));
  line('Tape ID', tape.id);
  if (past.length) loadReviews();
  else exportPair(activeReview);
}

function openTape(item) {
  if (item.id === tape?.id && !video.error) return;
  tape = item;
  $('experiment').open = false;
  $('title').textContent = tape.title;
  const q = tape.queue;
  $('excerpt').hidden = !q;
  $('excerpt').textContent = q ? 'Master excerpt · ' + clock(q.start_seconds) + ' to ' +
    (q.seconds === 'end' ? 'end' : clock(q.start_seconds + q.seconds)) + ' · Variants start at 0:00' : '';
  $('hint').textContent = (q ? 'Switch with A or B to keep your place within the excerpt.' :
    'Switch with A or B to review by playback time.') + ' Use VideoBench for frame alignment.';
  const hasB = tape.variants.length > 0;
  for (const id of ['variant','variants','hint']) $(id).hidden = !hasB;
  $('variants').replaceChildren(...tape.variants.map((v, i) =>
    new Option('B' + (i + 1) + ' · ' + v.file + ' · ' + size(v.bytes), String(i))));
  for (const button of $('list').querySelectorAll('button')) {
    if (button.dataset.id === tape.id) button.setAttribute('aria-current', 'true');
    else button.removeAttribute('aria-current');
  }
  load(tape.master, false);
}

function render() {
  const query = $('search').value.trim();
  const hits = tapes.filter(item => matches(item.title, query));
  $('empty').hidden = !!hits.length;
  $('count').textContent = query ? hits.length + ' of ' + tapes.length : tapes.length + (tapes.length === 1 ? ' tape' : ' tapes');
  $('list').replaceChildren(...hits.map(item => {
    const li = document.createElement('li'), button = document.createElement('button');
    const icon = $('message').querySelector('svg').cloneNode(true);
    icon.setAttribute('width','42');
    icon.setAttribute('height','28');
    const label = document.createElement('span'), info = document.createElement('small');
    label.textContent = item.title;
    const n = item.variants.length;
    info.textContent = n ? 'Master + ' + n + (n === 1 ? ' variant' : ' variants') : 'Master only';
    const reviews = item.experiment?.history.length;
    if (reviews) info.textContent += ' · ' + reviews + (reviews === 1 ? ' review' : ' reviews');
    label.append(info);
    button.append(icon, label);
    button.dataset.id = item.id;
    if (item.id === tape?.id) button.setAttribute('aria-current','true');
    button.onclick = () => {
      openTape(item);
      if (matchMedia('(max-width:700px)').matches) $('title').focus();
    };
    li.append(button);
    return li;
  }));
}

async function refresh() {
  const message = 'Cannot read the tape library. Check the server and try Refresh.';
  $('refresh').disabled = true;
  $('refresh-label').textContent = 'Checking…';
  try {
    const response = await fetch('/api/tapes', {cache:'no-store'});
    if (!response.ok) throw Error();
    const data = await response.json();
    if (!Array.isArray(data) || !data.every(validTape)) throw Error();
    tapes = data.sort((a,b) => (b.experiment?.history.length || 0) - (a.experiment?.history.length || 0));
    if ($('notice').textContent === message) notice('');
    $('deck').hidden = !tapes.length;
    $('message').hidden = !!tapes.length;
    if (!tapes.length) {
      video.pause();
      video.removeAttribute('src');
      video.load();
      tape = source = pending = null;
      clearReviews();
      $('status').textContent = 'Your tape library is empty';
      $('instructions').hidden = false;
    } else {
      if (!tapes.some(item => item.id === tape?.id)) openTape(tapes[0]);
      render();
    }
  } catch {
    if (tape) notice(message);
    else {
      $('status').textContent = message;
      $('instructions').hidden = true;
    }
  } finally {
    $('refresh').disabled = false;
    $('refresh-label').textContent = 'Refresh';
  }
}

$('refresh').onclick = refresh;
$('experiment').ontoggle = $('retry-reviews').onclick = loadReviews;
$('copy-pair').onclick = () => copyCommand($('open-pair'), $('pair-status'));
$('copy-recipe').onclick = () => copyCommand($('replay-command'), $('recipe-status'));
$('search').oninput = render;
$('master').onclick = () => load(tape.master);
$('variants').onchange = $('variant').onclick = () => load(tape.variants[$('variants').selectedIndex]);
$('list').onkeydown = event => {
  const items = [...$('list').querySelectorAll('button')], index = items.indexOf(event.target);
  const target = {ArrowDown:index+1, ArrowUp:index-1, Home:0, End:items.length-1}[event.key];
  if (Number.isInteger(target) && items[target]) {
    event.preventDefault();
    items[target].focus();
  }
};
document.addEventListener('keydown', event => {
  if (event.ctrlKey || event.altKey || event.metaKey || event.isComposing || !tape ||
      event.target.matches('input,select,textarea,[contenteditable]')) return;
  if (event.key.toLowerCase() === 'a') $('master').click();
  if (event.key.toLowerCase() === 'b' && tape.variants.length) $('variant').click();
});
loadSearch();
refresh();
