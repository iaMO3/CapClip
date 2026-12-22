(() => {
  const tabList = document.querySelector('.tour-tabs');
  const tabs = Array.from(tabList.querySelectorAll('[role="tab"]'));
  const selectTab = (tab, moveFocus = false) => {
    tabs.forEach(button => {
      const active = button === tab;
      button.setAttribute('aria-selected', String(active));
      button.tabIndex = active ? 0 : -1;
      document.getElementById(button.getAttribute('aria-controls')).hidden = !active;
    });
    if (moveFocus) tab.focus();
  };
  tabs.forEach(tab => tab.addEventListener('click', () => selectTab(tab)));
  tabList.addEventListener('keydown', event => {
    const index = tabs.indexOf(document.activeElement);
    if (index < 0) return;
    const keys = { ArrowLeft: (index + tabs.length - 1) % tabs.length, ArrowRight: (index + 1) % tabs.length, Home: 0, End: tabs.length - 1 };
    if (!(event.key in keys)) return;
    event.preventDefault();
    selectTab(tabs[keys[event.key]], true);
  });

  const $ = id => document.getElementById(id);
  const editor = $('demo-editor'), video = $('demo-video'), overlay = $('demo-overlay');
  const overview = $('overview-track'), highlight = $('range-highlight'), segments = $('segments');
  const handles = { start: $('start-handle'), end: $('end-handle') };
  const controls = [ $('demo-cut'), $('demo-delete'), $('demo-undo'), $('demo-redo'), $('demo-reset'), $('demo-speed'), $('demo-mute') ];
  let start = 2, end = 10, pieces = [{ start, end }], selected = 0, cursor = start;
  let past = [], future = [], activeDrag = null, exporting = false, recorder = null, chunks = [];
  let previewReady = false;
  const duration = () => Number.isFinite(video.duration) ? video.duration : 16;
  const clamp = (value, low, high) => Math.max(low, Math.min(high, value));
  const format = seconds => `${Math.floor(Math.max(0, seconds)/60).toString().padStart(2,'0')}:${(Math.max(0, seconds)%60).toFixed(1).padStart(4,'0')}`;
  const status = text => $('demo-status').textContent = text;
  const snapshot = () => ({ start, end, selected, cursor, pieces: pieces.map(piece => ({ ...piece })) });
  const history = () => { past.push(snapshot()); if (past.length > 50) past.shift(); future = []; };
  const restore = saved => { video.pause(); ({ start, end, selected, cursor, pieces } = saved); seek(cursor); render(); };
  const locate = time => pieces.findIndex(piece => time >= piece.start-.025 && time < piece.end-.025);
  const clipLength = () => pieces.reduce((total, piece) => total + piece.end-piece.start, 0);
  const seek = time => {
    cursor = clamp(time, 0, duration());
    if (previewReady) video.currentTime = cursor;
    updateClock();
  };
  const updateClock = () => {
    $('demo-clock').textContent = format(cursor);
    $('playhead').style.left = `${100*cursor/duration()}%`;
  };
  const updateButtons = () => {
    const piece = pieces[locate(cursor)];
    $('demo-cut').disabled = exporting || !piece || cursor-piece.start < .15 || piece.end-cursor < .15;
    $('demo-delete').disabled = exporting || pieces.length <= 1;
    $('demo-undo').disabled = exporting || past.length === 0;
    $('demo-redo').disabled = exporting || future.length === 0;
    $('demo-reset').disabled = exporting;
    $('demo-speed').disabled = exporting;
    $('demo-mute').disabled = exporting;
    $('demo-export').disabled = exporting;
  };
  const renderPieces = () => {
    segments.replaceChildren();
    const total = duration();
    pieces.forEach((piece, index) => {
      const element = document.createElement('button');
      element.type = 'button';
      element.className = `segment${index === selected ? ' is-selected' : ''}`;
      const span = piece.end-piece.start;
      element.style.setProperty('--segment-weight', span);
      element.style.setProperty('--segment-background', `${total/span*100}%`);
      element.style.setProperty('--segment-offset', `${(total-span > 0 ? piece.start/(total-span) : 0)*100}%`);
      element.setAttribute('aria-pressed', String(index === selected));
      element.setAttribute('aria-label', `Clip ${index+1}: ${format(piece.start)} to ${format(piece.end)}`);
      element.title = `Clip ${index+1} · ${format(span)}`;
      element.addEventListener('click', event => {
        if (exporting) return;
        const rect = element.getBoundingClientRect();
        selected = index;
        video.pause();
        seek(event.detail ? piece.start + clamp((event.clientX-rect.left)/rect.width,0,1)*span : piece.start);
        render();
      });
      segments.append(element);
    });
    const wave = $('demo-waveform');
    wave.replaceChildren();
    const bars = 120;
    for(let i=0;i<bars;i++) {
      const bar=document.createElement('i');
      const value= 15+55*Math.abs(Math.sin(i*.31)+.55*Math.sin(i*1.72))*.57+15*Math.abs(Math.sin(i*.09));
      bar.style.setProperty('--h',`${value.toFixed(1)}%`);wave.append(bar);
    }
  };
  const render = () => {
    const total = duration();
    $('start-value').textContent = format(start); $('end-value').textContent = format(end);
    $('clip-length').textContent = format(clipLength()); $('total-time').textContent = format(total);
    highlight.style.left = `${100*start/total}%`; highlight.style.width = `${100*(end-start)/total}%`;
    handles.start.setAttribute('aria-valuenow', start.toFixed(1)); handles.start.setAttribute('aria-valuetext', format(start));
    handles.end.setAttribute('aria-valuenow', end.toFixed(1)); handles.end.setAttribute('aria-valuetext', format(end));
    renderPieces(); updateClock(); updateButtons();
  };
  const seekOnOverview = event => { const rect=overview.getBoundingClientRect(); return clamp((event.clientX-rect.left)/rect.width,0,1)*duration(); };
  const adjustRange = (which, value) => {
    if(which==='start') start = clamp(Math.round(value*10)/10,0,end-.2);
    else end = clamp(Math.round(value*10)/10,start+.2,duration());
    pieces = [{ start, end }]; selected = 0;
    seek(which==='start' ? start : end); render();
  };
  for (const [which, handle] of Object.entries(handles)) {
    handle.addEventListener('pointerdown', event => {
      if (exporting) return;
      event.preventDefault(); event.stopPropagation(); video.pause(); history(); activeDrag=which;
      handle.setPointerCapture(event.pointerId);
    });
    handle.addEventListener('pointermove', event => { if(activeDrag===which) adjustRange(which,seekOnOverview(event)); });
    const finish = () => { if(activeDrag===which){activeDrag=null;status('Trim range updated. Play your selection.');} };
    handle.addEventListener('pointerup',finish); handle.addEventListener('pointercancel',finish);
    handle.addEventListener('keydown',event=>{
      if(exporting || !['ArrowLeft','ArrowRight','Home','End'].includes(event.key))return;
      event.preventDefault(); video.pause(); history();
      const current=which==='start'?start:end;
      const value=event.key==='Home'?0:event.key==='End'?duration():current+(event.key==='ArrowRight'?1:-1)*(event.shiftKey?1:.1);
      adjustRange(which,value);status('Trim range updated.');
    });
  }
  overview.addEventListener('pointerdown', event => { if(exporting || event.target.closest('.trim-handle'))return; video.pause(); seek(seekOnOverview(event)); const i=locate(cursor); if(i>=0)selected=i;render(); });
  const syncPlayback = () => { const playing=!video.paused; overlay.classList.toggle('playing',playing);overlay.querySelector('span').textContent=playing?'Ⅱ':'▶'; overlay.setAttribute('aria-label',playing?'Pause selected clips':'Play selected clips');$('demo-play').textContent=playing?'Ⅱ':'▶';$('demo-play').setAttribute('aria-label',playing?'Pause selected clips':'Play selected clips'); };
  const play = async () => {
    if (exporting) return;
    if (!previewReady) { status('Loading the sample video…'); return; }
    if(!video.paused){video.pause();return;}
    if(locate(cursor)<0) seek(pieces[0].start);
    else if (Math.abs(video.currentTime-cursor)>.1) video.currentTime=cursor;
    try { await video.play(); } catch (error) { status('Playback is unavailable in this browser.'); }
  };
  const stopRecording=()=>{if(recorder?.state==='recording')recorder.stop();};
  video.addEventListener('timeupdate',()=>{
    if(video.paused) return;
    cursor=video.currentTime;
    if(!video.paused){const index=locate(cursor); if(index<0){const next=pieces.find(piece=>piece.start>cursor+.025);if(next){seek(next.start);}else{video.pause();seek(pieces[pieces.length-1].end);stopRecording();}}}
    updateClock();updateButtons();
  });
  video.addEventListener('ended',()=>{stopRecording();syncPlayback();});
  video.addEventListener('play',syncPlayback); video.addEventListener('pause',syncPlayback);
  video.addEventListener('loadedmetadata',()=>{ previewReady=true;seek(cursor);render(); });
  video.addEventListener('error',()=>{status('The sample preview could not be loaded. The desktop app remains available.');});
  // Buffer the small same-origin sample once so precise seeking works even on hosts without byte-range support.
  fetch(video.querySelector('source').src).then(response=>{if(!response.ok)throw new Error('Sample unavailable');return response.blob();}).then(blob=>{video.src=URL.createObjectURL(blob);video.load();}).catch(()=>{video.load();});
  overlay.addEventListener('click',play);$('demo-play').addEventListener('click',play);
  $('demo-cut').addEventListener('click',()=>{const index=locate(cursor);const piece=pieces[index];if(!piece||cursor-piece.start<.15||piece.end-cursor<.15||exporting)return;video.pause();history();pieces.splice(index,1,{start:piece.start,end:cursor},{start:cursor,end:piece.end});selected=index+1;render();status('Clip split at the playhead.');});
  $('demo-delete').addEventListener('click',()=>{if(pieces.length<=1||exporting)return;video.pause();history();pieces.splice(selected,1);selected=Math.min(selected,pieces.length-1);seek(pieces[selected].start);render();status('Selected piece removed.');});
  $('demo-undo').addEventListener('click',()=>{if(!past.length||exporting)return;future.push(snapshot());restore(past.pop());status('Edit undone.');});
  $('demo-redo').addEventListener('click',()=>{if(!future.length||exporting)return;past.push(snapshot());restore(future.pop());status('Edit restored.');});
  $('demo-reset').addEventListener('click',()=>{if(exporting)return;video.pause();start=2;end=10;pieces=[{start,end}];selected=0;past=[];future=[];seek(start);render();status('Sample project reset.');});
  $('demo-mute').addEventListener('click',()=>{video.muted=!video.muted;$('demo-mute').setAttribute('aria-pressed',String(video.muted));$('demo-mute').querySelector('span').textContent=video.muted?'Muted':'Sound';});
  $('demo-speed').addEventListener('change',event=>{video.playbackRate=Number(event.target.value);});
  $('demo-theme').addEventListener('click',()=>{const light=editor.classList.toggle('demo-light');$('demo-theme').textContent=light?'☾':'☀';$('demo-theme').setAttribute('aria-label',light?'Switch to dark appearance':'Switch to light appearance');});
  $('demo-export').addEventListener('click',async()=>{
    if(exporting)return;
    if(!previewReady){status('Loading the sample video…');return;}
    const capture=video.captureStream||video.mozCaptureStream;
    if(!capture||typeof MediaRecorder==='undefined'){status('This browser cannot export the sample. Download CapClip to save your own clips.');return;}
    video.pause();seek(pieces[0].start);chunks=[];exporting=true;editor.classList.add('exporting');controls.forEach(control=>control.disabled=true);$('demo-export').textContent='Saving sample…';status('Recording your selection in real time.');
    try {
      const stream=capture.call(video);
      const type=['video/webm;codecs=vp9,opus','video/webm;codecs=vp8,opus','video/webm'].find(value=>MediaRecorder.isTypeSupported(value));
      recorder=new MediaRecorder(stream,type?{mimeType:type}:undefined);
      recorder.ondataavailable=event=>{if(event.data.size)chunks.push(event.data);};
      recorder.onstop=()=>{
        const blob=new Blob(chunks,{type:recorder.mimeType||'video/webm'}),url=URL.createObjectURL(blob),link=document.createElement('a');link.href=url;link.download='CapClip-sample.webm';link.click();setTimeout(()=>URL.revokeObjectURL(url),10000);exporting=false;editor.classList.remove('exporting');$('demo-export').textContent='Save sample clip ↗';updateButtons();status('Sample exported. For precise edits on your own files, use CapClip for Windows.');
      };
      recorder.start();await video.play();
    } catch(error){video.pause();exporting=false;editor.classList.remove('exporting');$('demo-export').textContent='Save sample clip ↗';updateButtons();status('Sample export is unavailable in this browser. The Windows editor supports real file exports.');}
  });
  render();
})();
