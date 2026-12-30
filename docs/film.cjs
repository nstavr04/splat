// Films the website's demo frame by frame on a clock of its own, so every frame is there. node film.cjs PUPPETEER OUT hero|notch|load|click|pull|hit|rub|catch
const [P,O,KIND]=[require(process.argv[2]),process.argv[3],process.argv[4]],fs=require('fs');
(async()=>{const dir=`${O}/${KIND}`;fs.mkdirSync(dir,{recursive:true});
const b=await P.launch({executablePath:'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--no-first-run'],userDataDir:`${O}/prof-${KIND}`}),p=await b.newPage();p.on('pageerror',e=>console.log('ERR',e.message));
await p.setViewport(KIND=='hero'?{width:1200,height:452}:{width:1440,height:560});
await p.evaluateOnNewDocument(()=>{let T=0,q=[],later=[];performance.now=()=>T;window.requestAnimationFrame=f=>(q.push(f),1);window.setTimeout=(f,ms=0)=>(later.push([T+ms,f]),1);window.setInterval=()=>1;Math.random=(s=>()=>(s=s*16807%2147483647)/2147483647)(7);window.__tick=ms=>{T+=ms;const due=later.filter(l=>l[0]<=T);later=later.filter(l=>l[0]>T);due.forEach(l=>l[1]());const n=q;q=[];n.forEach(f=>f(T))}});
await p.goto('http://localhost:8790/',{waitUntil:'networkidle0'});await p.addStyleTag({content:'header,footer{display:none!important}.play{padding:14px 20px!important;grid-template-rows:1fr!important;min-height:0!important}*{transition:none!important}'});
await p.waitForFunction(()=>ready,{polling:50}).catch(()=>{});
await p.evaluate(()=>{busy=true;size();window.menu=null;const was=draw;window.draw=()=>{was();if(!menu)return;const{x,y,on}=menu,w=196*k,row=25*k,items=['Open','Get Info','Rename','Throw with Splat'];g.fillStyle='#fff';box(x,y,w,row*4+12*k,9*k);g.fill();pen(3);g.textAlign='left';items.forEach((t,i)=>{const top=y+6*k+i*row;if(i===3){g.fillStyle=on?'#FFDB4D':'#fff';box(x+5*k,top,w-10*k,row,6*k);g.fill()}g.fillStyle=LINE;g.font=`${i===3?700:600} ${15*k}px "Chalkboard SE"`;g.fillText(t,x+14*k,top+17.5*k)});const h=hand;if(h){g.save();g.translate(h.x,h.y);g.beginPath();for(const[a,c]of[[0,0],[0,25],[6,20],[10,30],[16,27],[11,18],[19,18]])g.lineTo(a,c);g.closePath();g.fillStyle='#fff';g.fill();pen(3);g.restore()}};
window.shut=()=>{ready=false;set('load');stall=0;hand={x:me.x+me.w*.62,y:me.y+me.h*.72}};window.spot={notch:()=>({x:me.x+me.w/2,y:me.y+8*k}),file:()=>home(),ball:()=>rest(),pull:()=>{const a=rest();return{x:a.x-125*k,y:a.y+100*k}},menu:()=>({x:menu.x+70*k,y:menu.y+93*k}),
rub:i=>({x:pal.x+pal.w*(i%2?.12:.88),y:pal.y+pal.h*(.30+i*.11)}),yes:()=>{const r=$('catch').getBoundingClientRect(),s=scene.getBoundingClientRect();return{x:r.left-s.left+r.width/2,y:r.top-s.top+r.height*.6}}}});
const clip=await p.evaluate(kind=>{if(kind=='hero')return null;const m=['hit','rub','catch'].includes(kind)?pal:me,s=scene.getBoundingClientRect();return{x:Math.round(m.x+s.left-42),y:Math.round(m.y+s.top-14),width:Math.round(m.w+84),height:Math.round(m.h+62)}},KIND);
let n=0,film=true;const frame=async()=>{await p.evaluate(()=>__tick(40));if(film)await p.screenshot({path:`${dir}/${String(n++).padStart(4,'0')}.png`,...(clip?{clip}:{})})};
const wait=async s=>{for(let i=0;i<s*25;i++)await frame()};
const go=async(where,s,arg)=>{const a=await p.evaluate(()=>({...hand})),z=await p.evaluate((w,i)=>spot[w](i),where,arg),N=Math.round(s*25);for(let i=1;i<=N;i++){const q=i/N,e=q*q*(3-2*q);await p.evaluate(h=>{hand=h;move(h)},{x:a.x+(z.x-a.x)*e,y:a.y+(z.y-a.y)*e});await frame()}};
const run=f=>p.evaluate(f),say=t=>p.evaluate(t=>{hint.textContent=t},t);
const sling=async()=>{await run(()=>down(hand));await go('pull',.8);await wait(.35);await run(()=>up())};
const land=async()=>{for(let i=0;i<40&&await run(()=>mode)!='hit';i++)await frame()};
const clean=async()=>{await wait(.7);for(let i=0;i<7&&await run(()=>mode)=='hit';i++)await go('rub',.4,i);await wait(.7);await go('yes',.5);await wait(.25);await run(()=>{caught=true;set('done')});await run(()=>{hand=null});await wait(1.7)};
const cut=on=>{film=on};
await run(()=>shut());
if(KIND=='hero'){await say('Point at the notch');await wait(.6);await go('notch',.7);await run(()=>{ready=true;set('load')});await wait(.6);await go('file',.6);await run(()=>down(hand));await go('ball',.8);await run(()=>up());await wait(.5);await sling();await land();await clean()}
else if(KIND=='click'){await say('Right-click a file');await wait(.5);await go('file',.7);await wait(.2);await run(()=>{menu={x:hand.x+6*k,y:hand.y-30*k,on:false}});await wait(.45);await go('menu',.5);await run(()=>{menu.on=true});await wait(.5);await run(()=>{menu=null;ready=true;set('ready')});await wait(1.6)}
else if(KIND=='notch'){await say('Point at the notch');await wait(.7);await go('notch',.8);await run(()=>{ready=true;set('load')});await wait(2)}
else{cut(false);await go('notch',.2);await run(()=>{ready=true;set('load')});await wait(1);
 if(KIND=='load'){cut(true);await wait(.4);await go('file',.7);await wait(.15);await run(()=>down(hand));await go('ball',.9);await wait(.1);await run(()=>up());await wait(1.5)}
 else{await go('file',.2);await run(()=>down(hand));await go('ball',.3);await run(()=>up());await wait(.6);
  if(KIND=='pull'){cut(true);await wait(.5);await sling();await wait(1.3)}
  else{await run(()=>down(hand));await go('pull',.3);await run(()=>{up();hand={x:pal.x+pal.w*.7,y:pal.y+pal.h*.75}});
   if(KIND=='hit'){cut(true);await wait(.2);await land();await wait(2)}
   else{await land();await wait(.8);if(KIND=='rub')cut(true);for(let i=0;i<7&&await run(()=>mode)=='hit';i++)await go('rub',.4,i);if(KIND=='rub')await wait(1.6);else{await wait(.4);cut(true);await wait(.8);await go('yes',.6);await wait(.3);await run(()=>{caught=true;set('done')});await run(()=>{hand=null});await wait(1.8)}}}}}
console.log(KIND,n,'frames');await b.close()})().catch(e=>{console.log(e);process.exit(1)});
