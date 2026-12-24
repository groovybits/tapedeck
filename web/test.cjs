// SPDX-License-Identifier: MIT
// Run after cargo build with Playwright (Chrome and WebKit) and ffmpeg installed.
// Only test-generated, silent recordings under an isolated temp directory are used.
'use strict';
const assert = require('node:assert/strict');
const {spawn,execFileSync} = require('node:child_process');
const {mkdtempSync,rmSync,mkdirSync,readFileSync,writeFileSync,copyFileSync} = require('node:fs');
const {createHash}=require('node:crypto');
const {once} = require('node:events');
const {tmpdir} = require('node:os');
const {join} = require('node:path');
const {createInterface} = require('node:readline');
const {chromium,webkit} = require('playwright');
const cli = process.env.TAPEDECK || join(__dirname,'../target/debug/tapedeck');
const title = 'Alpine light · North';
const literal = 'München <img src=x>';
const text = (page,id) => page.locator('#'+id).textContent();
const media = (page,width) => page.waitForFunction(w=>{
  const v=document.querySelector('video');
  return v.readyState>=1 && v.videoWidth===w && !v.seeking;
},width);

function importQueue(temp,library,master) {
  const dir=join(temp,'export');
  mkdirSync(dir);
  function hash(data) {return createHash('sha256').update(data).digest('hex');}
  function write(name,value) {
    const data=JSON.stringify(value)+'\n';
    writeFileSync(join(dir,name),data);
    return hash(data);
  }
  function file(name) {
    const bytes=readFileSync(join(dir,name));
    return {bytes:bytes.length,sha256:hash(bytes)};
  }
  copyFileSync(master,join(dir,'A.mp4'));
  const variants=[320,480].map((width,i)=>{
    const name=i?'VB02.mp4':'B.mp4';
    execFileSync('ffmpeg',['-nostdin','-v','error','-n','-ss','2','-i',master,'-t','2','-vf','scale='+width+':-2',
      '-an','-c:v','libx264','-threads','2','-movflags','faststart',join(dir,name)]);
    return {id:'VB0'+(i+1),...file(name),codec:'h264',attempts:i+1,width,height:width*9/16,frames:48};
  });
  const sweep_sha256=write('sweep.json',{schema:'videobench.sweep.v1',start_seconds:2,seconds:2,
    variants:[320,480].map(width=>({preset:'medium',crf:23,width,height:width*9/16}))});
  const pin=write('Queue.json',{schema:'videobench.queue-tape.v1',source:file('A.mp4'),sweep_sha256,variants});
  const origin=JSON.parse(execFileSync(cli,['import-queue',library,'Queue excerpt',dir,pin]));
  const copy=join(temp,'review');
  execFileSync(cli,['open',library,origin.id,'VB02',copy]);
  const tape=JSON.parse(readFileSync(join(copy,'Tape.json')));
  tape.settings.preview={timesUs:[[2000000,2041667],[0,41667]],pairs:[[0,0],[1,1]],
    skipped:[false,false],partial:[false,false],truncated:[false,false],seek:false};
  writeFileSync(join(copy,'Tape.json'),JSON.stringify(tape));
  const first=JSON.parse(execFileSync(cli,['record',library,origin.id,'VB02',copy]));
  tape.settings.preview={timesUs:[[2000000,2041667,2083333],[0,41667]],pairs:[[1,1]],
    skipped:[true,false],partial:[false,true],truncated:[true,true],seek:true};
  // Synthetic full-file results have independent coverage from this short preview.
  tape.settings.vmaf={schema:'videobench.vmaf.v1',scope:'full-files',engine:'videobench-web-vmaf/2',
    version:'3.2.1',player:'0.5.10+26c4e9ae',source_sha256:tape.decks.map(deck=>deck.sha256),
    models:{neg:'vmaf_v0.6.1neg',v1:'vmaf_v1.0.16_3d0h',legacy:'vmaf_v0.6.1'},
    mean_milli:{neg:91734,v1:94600,legacy:95010},counts:[144,48],scored:46,target:[640,360],
    signal:'hlg-code-values',assumed709:[false,false],kernel:'bicubic',format:'yuv420p'};
  writeFileSync(join(copy,'Tape.json'),JSON.stringify(tape));
  const second=JSON.parse(execFileSync(cli,['record',library,first.id,'VB02',copy]));
  const reviews=JSON.parse(execFileSync(cli,['reviews',library,second.id,'VB02']));
  assert.equal(reviews.length,2);
  return {id:second.id,reviews};
}

async function checkExcerpt(page,{id,reviews},mobile) {
  const [prior,current]=reviews.map(r=>r.review_id);
  const requests=[];
  page.on('request',request=>{
    const path=new URL(request.url()).pathname;
    if(path.startsWith('/api/reviews/')) requests.push(path);
  });
  const time=async (width,expected)=>{
    await media(page,width);
    const actual=await page.locator('video').evaluate(v=>v.currentTime);
    assert.ok(Math.abs(actual-expected)<.05,'expected '+expected+' s, got '+actual);
  };
  const seek=t=>page.locator('video').evaluate((v,t)=>{v.currentTime=t;},t);
  await page.fill('#search','Queue');
  await page.getByRole('button',{name:/2 reviews/}).click();
  await time(640,2);
  assert.match(await text(page,'summary'),/VB01 · CRF 23 · No review yet/);
  await page.click('#summary');
  assert(await page.locator('#reviews').isHidden());
  assert.equal(await text(page,'open-pair'),'tapedeck open LIBRARY '+id+' VB01 review-VB01');
  assert.equal(await text(page,'replay-command'),'tapedeck recipe LIBRARY '+id+' replay-VB01 --variant VB01');
  assert.match(await text(page,'excerpt'),/0:02 to 0:04/);
  assert.match(await text(page,'hint'),/within the excerpt/);
  await seek(3.25);
  await page.evaluate(()=>{
    for (const id of ['variant','master','variant']) document.getElementById(id).click();
  });
  await time(320,1.25);
  assert.deepEqual(requests,[]);
  await page.selectOption('#variants','1');
  await time(480,1.25);
  await page.locator('#reviews').waitFor();
  assert.match(await text(page,'summary'),/VB02 · CRF 23 · 1 saved pair · Latest of 2/);
  assert.match(await text(page,'record'),/480 × 270 · 48 frames · 2 attempts/);
  const selected=page.getByRole('combobox',{name:'Selected review'});
  const compare=page.getByRole('combobox',{name:'Compare with'});
  assert.equal(await selected.inputValue(),current);
  assert.equal(await compare.inputValue(),prior);
  const command='tapedeck open LIBRARY '+id+' VB02 review-VB02';
  const recipe='tapedeck recipe LIBRARY '+id+' replay-VB02 --variant VB02';
  assert.equal(await text(page,'open-pair'),command+' --review '+current);
  assert.equal(await text(page,'replay-command'),recipe);
  assert.equal(await text(page,'replay-option'),'--variant VB02');
  assert(await page.locator('.command button').evaluateAll(list=>list.every(b=>b.scrollWidth<=b.clientWidth)));
  const rows=()=>page.locator('#evidence tr').evaluateAll(list=>list.map(r=>Array.from(r.cells,c=>c.textContent)));
  assert.deepEqual(await rows(),[
    ['Preview pairs','1','2'],['Samples A','3','2'],['Samples B','2','2'],
    ['Cue A','2.000 s','2.000 s'],['Cue B','0.000 s','0.000 s'],['Length','2.000 s','2.000 s'],
    ['Flags','A skipped · B partial · A/B truncated · Seek used','None'],
    ['Offline VMAF','Full files · 640 × 360','—'],['Signal','HLG code values · diagnostic only','—'],
    ['Frames A / B','144 / 48','—'],['Scored frames','46','—'],
    ['VMAF NEG','91.734','—'],['VMAF v1','94.600','—'],['VMAF legacy','95.010','—']
  ]);
  assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  if (process.env.TAPEDECK_SHOTS) await page.locator('#experiment').screenshot({
    path:join(process.env.TAPEDECK_SHOTS,mobile?'reviews-phone.png':'reviews-desktop.png')});
  // Exercise success and refusal without changing the system clipboard.
  await page.evaluate(()=>{
    Object.defineProperty(navigator,'clipboard',{value:{
      async writeText(value) {
        if (value.startsWith('tapedeck recipe')) throw Error('denied');
        window.copied=value;
      }
    }});
  });
  await page.getByRole('button',{name:'Copy VideoBench export command'}).click();
  assert.equal(await text(page,'pair-status'),'Copied');
  assert.equal(await page.evaluate(()=>window.copied),command+' --review '+current);
  await page.getByRole('button',{name:'Copy recipe command'}).click();
  assert.match(await text(page,'recipe-status'),/Command selected/);
  assert.equal(await page.evaluate(()=>window.getSelection().toString()),recipe);
  await selected.selectOption(prior);
  assert.equal(await text(page,'pair-status'),'');
  assert.equal(await compare.inputValue(),current);
  assert.deepEqual((await rows())[0],['Preview pairs','2','1']);
  assert.deepEqual((await rows()).at(-1),['VMAF legacy','—','95.010']);
  const earlier=command+'-r1-'+prior.slice(0,12)+' --review '+prior;
  assert.equal(await text(page,'open-pair'),earlier);
  assert.equal(await text(page,'replay-command'),recipe);
  await time(480,1.25);
  await page.click('#master');
  assert.match(await text(page,'summary'),/VB02 · CRF 23 · 2 saved pairs · Review 1 of 2/);
  assert.equal(await text(page,'open-pair'),earlier);
  await compare.selectOption(prior);
  assert.equal(await selected.inputValue(),current);
  assert.equal(await text(page,'open-pair'),command+' --review '+current);
  assert.deepEqual(requests,['/api/reviews/'+id+'/VB02']);
  await time(640,3.25);
  for(const t of [.25,4]) {
    await seek(t);
    await page.click('#variant');
    await time(480,0);
    assert.match(await text(page,'notice'),/Outside the encoded excerpt/);
    assert(await page.locator('video').evaluate(v=>v.paused));
    await page.click('#master');
    await time(640,2);
    assert(await page.locator('#notice').isHidden());
  }
  assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  await page.selectOption('#variants','0');
  await time(320,0);
  assert(await page.locator('#reviews').isHidden());
  assert.equal(await text(page,'evidence'),'');
  assert.equal(await text(page,'open-pair'),'tapedeck open LIBRARY '+id+' VB01 review-VB01');
  assert.equal(await text(page,'recipe-status'),'');
  // Never silently export an older review if the latest fails verification.
  await page.route('**/api/reviews/**',route=>route.fulfill({
    json:[reviews[0],{...reviews[1],summary:null}]
  }),{times:1});
  await page.selectOption('#variants','1');
  await page.locator('#reviews').waitFor();
  assert.equal(await selected.inputValue(),current);
  assert.match(await text(page,'review-status'),/could not be verified/);
  assert.equal(await text(page,'open-pair'),'');
  assert.doesNotMatch(await text(page,'evidence'),/VMAF|95\.010/);
  assert.equal(await text(page,'replay-command'),recipe);
  await selected.selectOption(prior);
  assert.equal(await text(page,'open-pair'),earlier);
  await page.getByRole('button',{name:/1 review/}).click();
  await page.selectOption('#variants','1');
  await time(480,0);
  assert(await page.locator('#reviews').isHidden());
  assert.equal(await text(page,'open-pair'),'');
  await page.route('**/api/reviews/**',route=>route.fulfill({status:503}),{times:1});
  await page.click('#summary');
  await page.locator('#retry-reviews').waitFor();
  assert.equal(await text(page,'open-pair'),'');
  await page.click('#retry-reviews');
  await page.locator('#reviews').waitFor();
  assert(await page.locator('#review-pickers').isHidden());
  assert.deepEqual((await rows())[0],['Preview pairs','2']);
  assert.equal(await text(page,'open-pair'),'tapedeck open LIBRARY '+reviews[1].parent+' VB02 review-VB02 --review '+prior);
}

async function checkHttp(url,master,queue) {
  const reviews=url+'api/reviews/'+queue.id+'/VB02';
  const response=await fetch(reviews);
  assert.equal(response.status,200);
  assert.equal(response.headers.get('cache-control'),'no-store');
  assert.deepEqual(await response.json(),queue.reviews);
  for (const review of queue.reviews) {
    assert.doesNotMatch(JSON.stringify(review.summary),/sha256|[a-f0-9]{64}|models|player|engine|version|timesUs/);
  }
  const direct=await fetch(url+'media/'+queue.id+'/review01.json');
  assert.equal(direct.status,404);
  const foreign=await fetch(reviews,{headers:{Origin:'https://fixture.invalid'}});
  assert.equal(foreign.status,403);
  assert(!foreign.headers.has('access-control-allow-origin'));
  assert.equal((await fetch(url+'api/reviews/'+queue.id+'/VB16')).status,404);
  assert.deepEqual(await (await fetch(url+'api/reviews/'+queue.id+'/VB01')).json(),[]);
  console.log('PASS review summaries agree with CLI, private report blocked, foreign origin refused and other tracks isolated');
  const list=await fetch(url+'api/tapes');
  assert.equal(list.status,200);
  const item=(await list.json()).find(t=>t.title===title);
  const file=url+'media/'+item.id+'/'+item.master.file;
  const head=await fetch(file,{method:'HEAD'});
  assert.equal(head.status,200);
  assert.equal(head.headers.get('content-length'),String(master.length));
  assert.equal(head.headers.get('content-type'),'video/mp4');
  assert.equal(head.headers.get('accept-ranges'),'bytes');
  assert.equal(head.headers.get('cache-control'),'no-store');
  assert.equal(head.headers.get('x-content-type-options'),'nosniff');
  assert.equal((await head.arrayBuffer()).byteLength,0);
  for (const [range,start,end] of [['0-1',0,2],['65534-65540',65534,65541],
      ['-32',master.length-32,master.length],['5-',5,master.length]]) {
    const part=await fetch(file,{headers:{Range:'bytes='+range}});
    assert.equal(part.status,206);
    assert.equal(part.headers.get('content-range'),'bytes '+start+'-'+(end-1)+'/'+master.length);
    assert.deepEqual(Buffer.from(await part.arrayBuffer()),master.subarray(start,end));
  }
  const denied=await fetch(file,{headers:{Range:'bytes='+master.length+'-'}});
  assert.equal(denied.status,416);
  assert.equal(denied.headers.get('content-range'),'bytes */'+master.length);
  const cross=await fetch(file,{headers:{Origin:'https://fixture.invalid'}});
  assert.equal(cross.status,403);
  assert(!cross.headers.has('access-control-allow-origin'));
  assert.equal((await fetch(url+'media/'+item.id+'/VB16.mp4')).status,404);
  console.log('PASS HEAD, exact range bytes, 416, foreign origin refusal and undeclared member');
}

async function check(url,mobile,queue,add) {
  const browser = mobile ? await webkit.launch({executablePath:process.env.WEBKIT_PATH}) : await chromium.launch({
    executablePath:process.env.CHROME_PATH, args:['--mute-audio','--disable-background-networking']});
  try {
    const page=await browser.newPage({viewport:mobile ? {width:390,height:844}:{width:1366,height:860},
      isMobile:mobile,hasTouch:mobile,serviceWorkers:'block'});
    page.setDefaultTimeout(8000);
    const errors=[];
    page.on('pageerror',e=>errors.push(e.message));
    await page.route('**/*',route=>{
      const req=new URL(route.request().url());
      if(req.origin!==new URL(url).origin) {
        errors.push(req.origin);
        return route.abort();
      }
      if(mobile && req.pathname==='/catalog.wasm') return route.fulfill({status:404});
      return route.continue();
    });
    await page.goto(url);
    if (add) {
      await page.locator('#instructions').waitFor();
      assert.match(await text(page,'instructions'),/tapedeck add LIBRARY TITLE MASTER/);
      await add();
      await page.click('#refresh');
      await page.waitForFunction(()=>typeof wasm?.matches==='function');
    }
    await page.locator('#list button').first().waitFor();
    assert.equal(await page.locator('#list button').count(),5);
    assert.equal(await page.locator('img').count(),0);
    await page.fill('#search','not present');
    await page.locator('#empty').waitFor();
    await page.fill('#search','ALPINE');
    assert.equal(await page.locator('#list button').count(),1);
    await page.click('#list button');
    assert.equal(await text(page,'title'),title);
    await page.fill('#search','');
    await media(page,640);
    assert.match(await text(page,'hash'),/^[0-9a-f]{64}$/);
    await page.locator('#master').focus();
    await page.evaluate(()=>{document.querySelector('video').currentTime=1.25;});
    await page.keyboard.press('b');
    await media(page,320);
    assert.equal(await text(page,'file'),'VB01.mp4');
    assert.ok(Math.abs(await page.locator('video').evaluate(v=>v.currentTime)-1.25)<.05);
    await page.selectOption('#variants','1');
    await media(page,480);
    assert.equal(await text(page,'file'),'VB02.mp4');
    await page.locator('video').evaluate(v=>v.play());
    await page.click('#master');
    await media(page,640);
    await page.waitForFunction(()=>{const v=document.querySelector('video');return !v.paused && v.currentTime>1.3;});
    await page.locator('video').evaluate(v=>v.pause());
    // Verify the generated color bars really decode after the switch. A
    // working playback clock alone does not establish a non-black picture.
    await page.waitForFunction(()=>{
      const video=document.querySelector('video');
      if (video.readyState<2) return false;
      const canvas=document.createElement('canvas');
      const context=canvas.getContext('2d');
      context.drawImage(video,0,0,16,9);
      return context.getImageData(0,0,16,9).data.some((v,i)=>i%4!==3 && v>80);
    });
    assert.equal(await page.locator('#master').getAttribute('aria-pressed'),'true');
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
    if (process.env.TAPEDECK_SHOTS) await page.screenshot({
      path:join(process.env.TAPEDECK_SHOTS,mobile?'phone.png':'desktop.png'),fullPage:true});
    await checkExcerpt(page,queue,mobile);
    await page.fill('#search','München');
    await page.click('#list button');
    assert.equal(await text(page,'title'),literal);
    assert(await page.locator('#excerpt').isHidden());
    assert(await page.locator('#experiment').isHidden());
    assert.equal(await text(page,'open-pair'),'');
    assert.equal(await text(page,'replay-command'),'');
    assert.ok(await page.locator('#variant').isHidden());
    assert.equal(await page.locator('img').count(),0);
    assert.deepEqual(errors,[]);
    console.log('PASS',mobile?'mobile WebKit, fallback search':'Chrome, Rust/Wasm search',
      'literal titles, paused and playing A/B, queue excerpt, rapid switching, recipe, review comparisons, pinned exports, copy fallback, retry, unverified review, bounds and master-only');
  } finally { await browser.close(); }
}

async function test() {
  const temp=mkdtempSync(join(tmpdir(),'tapedeck-ui-')), library=join(temp,'library');
  mkdirSync(library);
  let server;
  try {
    const files=[640,320,480].map(width=>{
      const file=join(temp,width+'.mp4');
      execFileSync('ffmpeg',['-nostdin','-v','error','-n','-f','lavfi','-i',
        'testsrc2=size='+width+'x'+(width*9/16)+':rate=24:duration=6',
        '-an','-c:v','libx264','-threads','2','-movflags','faststart',file]);
      return file;
    });
    server=spawn(cli,['serve',library,'0'],{stdio:['ignore','pipe','inherit']});
    const [url]=await Promise.race([
      once(createInterface({input:server.stdout}),'line',{signal:AbortSignal.timeout(6000)}),
      once(server,'exit').then(([code])=>{throw Error('TapeDeck exited before serving the test library ('+code+')');})
    ]);
    assert.match(url,/^http:\/\/127\.0\.0\.1:\d+\/$/);
    const queue={};
    await check(url,false,queue,async()=>{
      execFileSync(cli,['add',library,title,...files]);
      execFileSync(cli,['add',library,literal,files[0]]);
      Object.assign(queue,importQueue(temp,library,files[0]));
      await checkHttp(url,readFileSync(files[0]),queue);
    });
    await check(url,true,queue);
  } finally {
    if (server && server.exitCode===null && server.kill()) await once(server,'exit');
    rmSync(temp,{recursive:true,force:true});
  }
}
test().catch(error=>{console.error(error);process.exitCode=1;});
