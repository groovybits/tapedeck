#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Exercise review selection in fresh CLI processes using only generated fixtures."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile


CLI = os.environ.get('TAPEDECK', Path(__file__).resolve().parents[1] / 'target/debug/tapedeck')


def run(*args, reject=False):
    result = subprocess.run([CLI, *args], capture_output=True, text=True, timeout=30,
                            env={'PATH': os.environ.get('PATH', os.defpath)})
    if reject:
        assert result.returncode == 1, (args, result.returncode, result.stderr)
        return
    assert result.returncode == 0, (args, result.stderr)
    return json.loads(result.stdout)


# The archive treats media as opaque bytes. The reports cover an incomplete
# capture, a measured experiment with a gap, and a preview with no pairs.
FLAGGED = dict(sides=['a', 'b'], startMs=[500, 25], preview=dict(
    timesUs=[[500000, 550000], [25000]], pairs=[[0, 0]], skipped=[True, False],
    partial=[False, True], truncated=[True, False], seek=True))
MEASURED = dict(sides=['a', 'b'], startMs=[1000, 0], lengthMs=1000, preview=dict(
    timesUs=[[1000000, 1100000, 1200000, 1300000], [0, 100000, 300000]],
    pairs=[[0, 0], [1, 1], [3, 2]], skipped=[False, False], partial=[False, False],
    truncated=[False, False], seek=False),
    experiment=dict(rates=[500, 1200], mse=3.25, pairIndex=2, distance=5))
UNPAIRED = dict(sides=['a', 'b'], startMs=[0, 0], lengthMs=750, preview=dict(
    timesUs=[[0], [50000, 100000]], pairs=[], skipped=[False, True],
    partial=[True, False], truncated=[False, True], seek=False))
LIKELY = dict(sides=['a', 'b'], startMs=[0, 0], lengthMs=1000,
              preview=dict(MEASURED['preview'], pairs=[[0, 0], [3, 3]],
                           timesUs=[[0, 100000, 200000, 300000], [1, 99999, 200002, 300000]]),
              likely=dict(reason='similar-neighbors', starts=[1]))


def evidence(variant):
    # Synthetic evidence tests interchange only. Counts are independent of sample pairs.
    return dict(schema='videobench.vmaf.v1', scope='full-files', engine='videobench-mac-vmaf/2',
                version='3.2.1', player='0.5.10+26c4e9ae',
                source_sha256=[hashlib.sha256(x.encode()).hexdigest() for x in ('master', variant)],
                models=dict(neg='vmaf_v0.6.1neg', v1='vmaf_v1.0.16_3d0h', legacy='vmaf_v0.6.1'),
                mean_milli=dict(neg=91734, v1=94600, legacy=95010), counts=[48, 47], scored=46,
                target=[640, 360], signal='bt709', assumed709=[True, False],
                kernel='bicubic', format='yuv420p')


def summary(settings):
    preview = settings.get('preview')
    if preview is None:
        keys = ('scope', 'mean_milli', 'counts', 'scored', 'target', 'signal', 'assumed709')
        return dict(samples=None, start_ms=settings['startMs'], length_ms=settings.get('lengthMs'),
                    vmaf={k: settings['vmaf'][k] for k in keys})
    result = dict(samples=list(map(len, preview['timesUs'])), start_ms=settings['startMs'],
                  length_ms=settings.get('lengthMs'), skipped=preview['skipped'],
                  partial=preview['partial'], truncated=preview['truncated'], seek=preview['seek'])
    if 'vmaf' in settings:
        keys = ('scope', 'mean_milli', 'counts', 'scored', 'target', 'signal', 'assumed709')
        result['vmaf'] = {k: settings['vmaf'][k] for k in keys}
    return result


def reject_invalid(library, tape_id, pair, doc):
    before = set(library.iterdir())
    settings = doc['settings']
    for invalid in (dict(settings, vmaf=None), dict(settings, vmaf=evidence('VB02')),
                    dict(settings, vmaf=dict(settings['vmaf'], scored=48)),
                    dict(settings, vmaf=dict(settings['vmaf'], url='private')),
                    {k: v for k, v in settings.items() if k not in ('preview', 'vmaf')},
                    dict(settings, preview=None, experiment=MEASURED['experiment'])):
        (pair / 'Tape.json').write_text(json.dumps(dict(doc, settings=invalid)))
        run('record', library, tape_id, 'VB01', pair, reject=True)
    foreign = run('reviews', library, tape_id, 'VB02')[-1]['review_id']
    for invalid in (dict(doc, program=1), dict(doc, review_id=foreign),
                    dict(doc, review_id='1234'), dict(doc, review_id='0' * 64)):
        (pair / 'Tape.json').write_text(json.dumps(invalid))
        run('record', library, tape_id, 'VB01', pair, reject=True)
    for key in ('program', 'programId', 'proxy'):
        decks = [doc['decks'][0], dict(doc['decks'][1], **{key: 1})]
        (pair / 'Tape.json').write_text(json.dumps(dict(doc, decks=decks)))
        run('record', library, tape_id, 'VB01', pair, reject=True)
    # The media bytes and digest order are correct. Either generated transport
    # label still disqualifies the pair, including a case-changed suffix.
    for side, label in ((0, 'news (TS preview).mp4'), (1, 'clip (TS copy 1 · P42 · video only).mp4'),
                        (0, '(ts COPY 12 · p456).MP4'), (1, '(TS PREVIEW).MP4')):
        decks = list(doc['decks'])
        decks[side] = dict(decks[side], label=label)
        (pair / 'Tape.json').write_text(json.dumps(dict(doc, decks=decks)))
        run('record', library, tape_id, 'VB01', pair, reject=True)
    assert set(library.iterdir()) == before


def reject_reassigned_report(tmp, restored, tape_id):
    # Give a valid report a different variant and recompute the manifest pin.
    # Every file hash still matches, but the VMAF evidence belongs to VB01.
    manifest = json.loads((restored / tape_id / 'tape.json').read_bytes())
    manifest['experiment']['history'][-1]['variant'] = 'VB02'
    raw = json.dumps(manifest, sort_keys=True, separators=(',', ':')).encode()
    other = hashlib.sha256(raw).hexdigest()
    shutil.copytree(restored / tape_id, restored / other)
    (restored / other / 'tape.json').write_bytes(raw)
    run('verify', restored, other, reject=True)
    latest = run('reviews', restored, other, 'VB02')[-1]
    assert latest['summary'] is None
    for args in ([], ['--review', latest['review_id']]):
        run('open', restored, other, 'VB02', tmp / 'invalid', *args, reject=True)
        assert not (tmp / 'invalid').exists()
    # Carrying this history into a fresh revision must also fail at staging.
    run('record', restored, other, 'VB02', tmp / 'VB02', reject=True)
    assert {p.name for p in restored.iterdir()} == {tape_id, other}


def open_pair(library, tape_id, variant, out, history, selected, explicit=False):
    selector = ['--review', selected] if explicit else []
    receipt = run('open', library, tape_id, variant, out, *selector)
    assert receipt == json.loads((out / 'Review.json').read_bytes())
    assert receipt['tape_id'] == tape_id and receipt['variant'] == variant
    assert receipt['selected_review_id'] == selected and receipt['history'] == history
    raw = (out / 'Tape.json').read_bytes()
    assert receipt['tape_sha256'] == hashlib.sha256(raw).hexdigest()
    assert (out / 'A.mp4').read_bytes() == b'master'
    assert (out / 'B.mp4').read_bytes() == variant.encode()
    assert receipt['schema'] == 'ensomnia.review.v2'
    doc = json.loads(raw)
    assert doc['review_id'] == selected
    return doc


def test(tmp):
    restored = tmp / 'restored'
    run('setup', restored)
    history = []
    expected = {'VB01': [], 'VB02': []}
    graph = dict(schema='videobench.vmaf-graph.v1',
                 columns=['neg', 'v1', 'legacy', 'psnr_y', 'psnr_cb', 'psnr_cr', 'float_ssim',
                          'cambi_full_reference', 'cambi_source', 'cambi', 'integer_motion3'],
                 rows=[[0, 1, 3, 90, 94, 95, 42, 43, 44, 1, 0, 0, 0, 2],
                       [3, 4, 5, 93.468, 95.2, 95.02, 41, 42, 43, 0.9, 1, 2, 3, 4]])
    scores = dict(vmaf=dict(evidence('VB01'), scored=2), vmaf_graph=graph)
    readings = [[0, 0], [64, 65025], [5, 3.25]]
    ratings = [dict(type='overall', score=4, pair=None), dict(type='detail', score=2, pair=3)]
    deck = dict(sampleRate=48000, frames=48000, binFrames=24000,
                channels=[[[-0.8, 0.65, 0.3], [-0.5, 0.5, 0.27]]])
    audio = dict(decks=[deck, deck], driftUs=[None, 0, 23, -12])
    annotated = dict(MEASURED, readings=readings, ratings=ratings, audio=audio)
    # Same measurements, different positions. Neither the experiment's pair
    # nor the sparse source indices identify the cursor in either report.
    first_selection = dict(previewPair=0, quality=dict(row=1, metric='integer_motion3'))
    second_selection = dict(previewPair=1, quality=dict(row=0, metric='v1'))
    sequence = [('VB01', FLAGGED), ('VB01', MEASURED), ('VB02', FLAGGED),
                ('VB01', MEASURED), ('VB01', UNPAIRED),
                ('VB02', dict(FLAGGED, audio=dict(decks=[None, deck], driftUs=[]))),
                ('VB02', dict(MEASURED, audio=audio)),
                ('VB02', dict(MEASURED, readings=readings)),
                ('VB02', dict(MEASURED, ratings=ratings)),
                ('VB02', dict(MEASURED, selection=dict(previewPair=2))),
                ('VB02', dict(UNPAIRED, selection=dict(gapStep=0))),
                ('VB02', LIKELY),
                ('VB02', dict(MEASURED, vmaf=evidence('VB02'))),
                ('VB01', dict(LIKELY, **scores, readings=readings[:2],
                              selection=dict(gapStep=2, quality=first_selection['quality']))),
                ('VB01', dict(UNPAIRED, vmaf=evidence('VB01'))),
                ('VB01', dict(sides=['a', 'b'], startMs=[0, 0], vmaf=evidence('VB01'))),
                ('VB01', dict(sides=['a', 'b'], startMs=[0, 0], preview=None, vmaf=evidence('VB01'))),
                ('VB01', dict(sides=['a', 'b'], startMs=[0, 0], **scores,
                              selection=dict(quality=first_selection['quality']))),
                ('VB01', dict(annotated, **scores, selection=first_selection)),
                ('VB01', dict(annotated, **scores, selection=second_selection))]

    # Only the newest revision survives. No parent library or exported pair
    # can supply the reports when we list and reopen them again.
    with tempfile.TemporaryDirectory(dir=tmp) as source:
        work = Path(source)
        library = work / 'library'
        files = [work / (label + '.mp4') for label in ('master', 'VB01', 'VB02')]
        for path in files:
            path.write_bytes(path.stem.encode())
        tape_id = run('add', library, 'Generated history', *files)['id']
        for i, (variant, settings) in enumerate(sequence):
            rows = expected[variant]
            assert run('reviews', library, tape_id, variant) == rows
            pair = work / f'pair-{i}'
            latest = rows[-1]['review_id'] if rows else None
            doc = open_pair(library, tape_id, variant, pair, history, latest)
            if latest is None:
                assert 'preview' not in doc['settings']
                assert 'selection' not in doc['settings']
            doc['settings'] = settings
            if variant == 'VB01' and 'vmaf' in settings:
                reject_invalid(library, tape_id, pair, doc)
            if ('selection' in settings or 'audio' in settings or 'likely' in settings) and 'vmaf' not in settings:
                # Preview-only data cannot claim another track's review.
                foreign = dict(doc, review_id=expected['VB01'][-1]['review_id'])
                (pair / 'Tape.json').write_text(json.dumps(foreign))
                run('record', library, tape_id, variant, pair, reject=True)
            if settings.get('selection') == first_selection:
                before = set(library.iterdir())
                for invalid in (dict(readings=readings[:2]), dict(readings=readings + [[0, 0]]),
                                dict(audio=None), dict(audio=dict(audio, samples=[0, 1])),
                                dict(audio=dict(audio, driftUs=[0, None])),
                                dict(audio=dict(audio, driftUs=[None, 1, 0])),
                                dict(ratings=[dict(type='audio', score=4, pair=0)]),
                                dict(ratings=[dict(type='overall', score=3)])):
                    bad = dict(doc, settings=dict(settings, **invalid))
                    (pair / 'Tape.json').write_text(json.dumps(bad))
                    run('record', library, tape_id, variant, pair, reject=True)
                for invalid in (None, {}, dict(previewPair=3), dict(quality=dict(row=2, metric='neg')),
                                dict(quality=dict(row=0, metric='integer_motion2'))):
                    bad = dict(doc, settings=dict(settings, selection=invalid))
                    (pair / 'Tape.json').write_text(json.dumps(bad))
                    run('record', library, tape_id, variant, pair, reject=True)
                assert set(library.iterdir()) == before
            (pair / 'Tape.json').write_text(json.dumps(doc))
            saved = run('record', library, tape_id, variant, pair)
            parent, tape_id = tape_id, saved['id']
            assert tape_id != parent
            listing = run('reviews', library, tape_id, variant)
            review_id = listing[-1]['review_id']
            assert re.fullmatch('[0-9a-f]{64}', review_id)
            assert all(row['review_id'] != review_id for row in history)
            event = dict(variant=variant, parent=parent, pairs=len((settings.get('preview') or {}).get('pairs', [])),
                         review_id=review_id)
            history.append(event)
            rows.append(dict(event, summary=summary(settings)))
            assert listing == rows
        shutil.copytree(library / tape_id, restored / tape_id)

    assert run('verify', restored, tape_id) == saved
    for variant, rows in expected.items():
        assert run('reviews', restored, tape_id, variant) == rows
        doc = open_pair(restored, tape_id, variant, tmp / variant, history, rows[-1]['review_id'])
        assert doc['settings'] == next(s for v, s in reversed(sequence) if v == variant)
    for i, (event, (variant, settings)) in enumerate(zip(history, sequence)):
        doc = open_pair(restored, tape_id, variant, tmp / f'review-{i}', history,
                        event['review_id'], explicit=True)
        assert doc['settings'] == settings

    existing = tmp / 'VB01'
    before = {p.name: p.read_bytes() for p in existing.iterdir()}
    first = expected['VB01'][0]['review_id']
    wrong_variant = expected['VB02'][0]['review_id']
    for invalid in ('0' * 64, first[:-1], wrong_variant):
        missing = tmp / 'rejected'
        for output in (missing, existing):
            run('open', restored, tape_id, 'VB01', output, '--review', invalid, reject=True)
        assert not missing.exists()
        assert {p.name: p.read_bytes() for p in existing.iterdir()} == before
    run('open', restored, tape_id, 'VB01', existing, '--review', first, reject=True)
    assert {p.name: p.read_bytes() for p in existing.iterdir()} == before
    assert run('verify', restored, tape_id) == saved
    reject_reassigned_report(tmp, restored, tape_id)
    print(f'PASS {len(history)} reviews, readings, ratings, audio levels and drift, saved pairs, gaps, likely hints and quality positions, '
          'distinct IDs for repeated settings, latest and historical pairs, '
          'portable summaries, VMAF alone and with zero preview pairs, rejected selectors, '
          'wrong media, programs, transport labels and re-pinned variant tampering')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as folder:
        test(Path(folder).resolve())
