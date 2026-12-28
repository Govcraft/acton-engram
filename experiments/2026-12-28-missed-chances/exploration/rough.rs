use std::thread;
#[derive(Clone)] struct R(u64);
impl R{fn n(&mut self)->u64{self.0=self.0.wrapping_add(0x9e3779b97f4a7c15);let mut z=self.0;z=(z^(z>>30)).wrapping_mul(0xbf58476d1ce4e5b9);z=(z^(z>>27)).wrapping_mul(0x94d049bb133111eb);z^(z>>31)}
fn f(&mut self)->f64{(self.n()>>11) as f64/(1u64<<53) as f64}
fn i(&mut self,n:usize)->usize{(self.f()*n as f64) as usize}
fn g(&mut self)->f64{(-2.0*(1.0-self.f()).ln()).sqrt()*(6.283185307*self.f()).cos()}}
const D:usize=16; type E=[f32;D];
fn unit(r:&mut R)->E{let mut e=[0f32;D];let mut s=0.0;for x in &mut e{*x=r.g() as f32;s+=*x**x;}let s=s.sqrt();for x in &mut e{*x/=s}e}
fn mix(a:&E,b:&E,k:f32)->E{let mut e=[0f32;D];let mut s=0.0;for i in 0..D{e[i]=a[i]+k*b[i];s+=e[i]*e[i];}let s=s.sqrt();for x in &mut e{*x/=s}e}
fn dot(a:&E,b:&E)->f32{let mut s=0.0;for i in 0..D{s+=a[i]*b[i]}s}
#[derive(Clone,Copy,PartialEq,Debug)] enum Sc{Lasting,Recent,NoPattern,Changing,Critical}
struct P{e:E,x:usize,t:f64,v:f64,topic:usize,born:usize,useful:bool,until:usize,crit:bool}
struct X{gist:f64,}
struct M{act:f64,cue:E,need:Option<usize>,new:(usize,usize)}
struct W{p:Vec<P>,x:Vec<X>,m:Vec<M>}
const N:usize=1500; const K:usize=30;
fn world(seed:u64,sc:Sc)->W{let mut r=R(seed.wrapping_mul(7919)+17);let c:Vec<E>=(0..K).map(|_|unit(&mut r)).collect();
 let mut w=W{p:vec![],x:vec![],m:vec![]};let mut act=0.0;
 for i in 0..N{act+=if r.f()<0.05{2000.0}else{20.0+980.0*r.f()};
  let h=1+r.i(K);let mut topic=r.i(h);
  let mut need=None; let u=unit(&mut r); let mut cue=mix(&c[topic],&u,0.5);
  let q=r.f();
  if q<0.6{ // question
    if sc==Sc::Critical && r.f()<0.1 {topic=r.i(K)}
    let want_crit=sc==Sc::Critical && r.f()<0.1;
    let ws:Vec<(usize,f64)>=w.p.iter().enumerate().filter(|(_,p)|p.topic==topic).map(|(j,p)|{let age=(i-p.born) as f64;(j,match sc{
      Sc::Lasting=>p.useful as u8 as f64, Sc::NoPattern=>1.0, Sc::Recent=>(-age/150.0).exp(),
      Sc::Changing=>(p.useful&&i<p.until) as u8 as f64,
      Sc::Critical=>if want_crit {p.crit as u8 as f64}else{(p.useful&&!p.crit&&i<p.until) as u8 as f64}})}).collect();
    let s:f64=ws.iter().map(|a|a.1).sum(); if s>0.0{let mut z=r.f()*s;for (j,a) in ws{z-=a;if z<=0.0&&a>0.0{need=Some(j);break}}
     if let Some(j)=need{cue=mix(&w.p[j].e,&u,0.5)}}}
  let a=w.p.len(); if r.f()<0.5{let x=w.x.len();w.x.push(X{gist:2.0+r.i(7) as f64});
   for _ in 0..1+r.i(6){let useful=r.f()<0.3;let crit=sc==Sc::Critical&&r.f()<0.03;let g=unit(&mut r);
    let lv=if crit{4}else if r.f()<0.5{if useful{2+r.i(3)}else{r.i(3)}}else{r.i(5)};
    let until=i+1+(-(1.0-r.f()).ln()*300.0) as usize;
    w.p.push(P{e:mix(&c[topic],&g,0.6),x,t:3.0+r.i(13) as f64,v:(1u32<<lv) as f64,topic,born:i,useful,until,crit})}}
  let b=w.p.len(); w.m.push(M{act,cue,need,new:(a,b)});}
 w}
#[derive(Clone,Copy,Debug,PartialEq)] struct V{f:f64,m:f64,evid:bool,oracle:bool,check:f64,err:f64,budget:f64}
#[derive(Default,Clone,Copy)] struct O{hit:f64,q:f64,alive:f64,tok:f64,ch:f64,cq:f64}
fn run(w:&W,v:V,seed:u64)->O{let (c,fl,bo,nn)=(1.5f64,0.05f64,0.5f64,5.0f64);let af=(c/fl).ln();let n=w.p.len();
 let mut age=vec![(c).ln();n];let mut at=vec![0.0;n];let mut rc=vec![0.0;n];let mut alive:Vec<usize>=vec![];let mut o=O::default();
 let mut sel=vec![];
 for (i,m) in w.m.iter().enumerate(){let mut r=R(seed^((i as u64)<<20)^0xabc);
  alive.retain(|&j|age[j]+(m.act-at[j])/v.f/w.p[j].v<af);
  let mut cand:Vec<(usize,f64)>=alive.iter().filter_map(|&j|{let p=1.0/(1.0+(-12.0*(dot(&m.cue,&w.p[j].e) as f64-0.7)).exp());(p>=0.1).then_some((j,p))}).collect();
  let mut paid:Vec<usize>=vec![];let mut left=v.budget;sel.clear();
  loop{let mut b=(usize::MAX,0.0,0.0);for (k,&(j,p)) in cand.iter().enumerate(){let q=&w.p[j];let cost=q.t+if paid.contains(&q.x){0.0}else{w.x[q.x].gist};if cost<=left&&p/cost>b.1{b=(k,p/cost,cost)}}
   if b.0==usize::MAX{break}let (j,p)=cand.swap_remove(b.0);left-=b.2;if !paid.contains(&w.p[j].x){paid.push(w.p[j].x)}sel.push((j,p));}
  if i>=N/3{o.alive+=alive.len() as f64;o.tok+=v.budget-left;if let Some(j)=m.need{let h=sel.iter().any(|s|s.0==j) as u8 as f64;o.q+=1.0;o.hit+=h;if w.p[j].crit{o.cq+=1.0;o.ch+=h}}}
  let checked=r.f()<v.check;
  for &(j,p) in &sel{let e=R(seed^((i as u64)<<20)^((j as u64)<<40)^5).f()<v.err;
   let needed=(m.need==Some(j))!=e;
   let (cr,ms)=if checked&&v.evid{if needed{(1.0,0.0)}else{(0.0,p)}}else{(p,0.0)};
   let d=(m.act-at[j])/v.f/w.p[j].v;age[j]+=d;rc[j]*=(-d).exp();at[j]=m.act;
   if cr>0.0{let s=c*(-age[j]).exp();let s2=(s+bo*cr*(1.0-s/c)/(1.0+rc[j]/nn)).min(c);rc[j]+=cr;age[j]=(c/s2).ln();}
   if ms>0.0{age[j]+=ms*v.m/w.p[j].v;}}
  if v.oracle{} 
  for j in m.new.0..m.new.1{at[j]=m.act;alive.push(j)}}
 let k=(N-N/3) as f64;o.alive/=k;o.tok/=k;o}
fn main(){let a:Vec<String>=std::env::args().collect();let (tune,test):(u64,u64)=(a[1].parse().unwrap(),a[2].parse().unwrap());let check:f64=a[3].parse().unwrap();let err:f64=a[4].parse().unwrap();let budget:f64=a[5].parse().unwrap();
 let inf=1e18;let fs=[20e3,40e3,80e3,320e3,1e6,1e7,inf];let ms=[1.0,4.0,8.0,16.0];
 let b=V{f:inf,m:0.0,evid:false,oracle:false,check,err,budget};
 let mut groups:Vec<(&str,Vec<V>)>=vec![("no fading",vec![b]),("tokens, credit=prob",fs[..6].iter().map(|&f|V{f,..b}).collect()),("tokens, checked credit",fs[..6].iter().map(|&f|V{f,evid:true,..b}).collect()),
 ("+ missed chances",fs.iter().flat_map(|&f|ms.iter().map(move|&m|V{f,m,evid:true,..b})).collect())];
 groups.push(("missed chances only",ms.iter().map(|&m|V{m,evid:true,..b}).collect()));
 for sc in [Sc::Lasting,Sc::Changing,Sc::Recent,Sc::NoPattern,Sc::Critical]{
  let vs:Vec<V>=groups.iter().flat_map(|g|g.1.clone()).collect();
  let ev=|seeds:std::ops::Range<u64>,vs:&Vec<V>|->Vec<Vec<O>>{let ss:Vec<u64>=seeds.collect();thread::scope(|t|{let hs:Vec<_>=(0..4).map(|k|{let ss=&ss;t.spawn(move||ss.iter().skip(k).step_by(4).map(|&s|{let w=world(s,sc);vs.iter().map(|&v|run(&w,v,s)).collect::<Vec<O>>()}).collect::<Vec<_>>())}).collect();hs.into_iter().flat_map(|h|h.join().unwrap()).collect()})};
  let tr=ev(0..tune,&vs);let mean=|rs:&Vec<Vec<O>>,k:usize|{rs.iter().map(|r|r[k].hit/r[k].q).sum::<f64>()/rs.len() as f64};
  let mut best=vec![];let mut k0=0;for g in &groups{let k=(k0..k0+g.1.len()).max_by(|&a,&b|mean(&tr,a).total_cmp(&mean(&tr,b))).unwrap();best.push(vs[k]);k0+=g.1.len();}
  let te=ev(100000..100000+test,&best);println!("== {sc:?}");
  for (k,g) in groups.iter().enumerate(){let n=te.len() as f64;let d:Vec<f64>=te.iter().map(|r|100.0*(r[k].hit/r[k].q-r[2].hit/r[2].q)).collect();let md=d.iter().sum::<f64>()/n;let sd=(d.iter().map(|x|(x-md).powi(2)).sum::<f64>()/(n-1.0)).sqrt();
   let al=te.iter().map(|r|r[k].alive).sum::<f64>()/n;let tk=te.iter().map(|r|r[k].tok).sum::<f64>()/n;let (ch,cq)=te.iter().fold((0.0,0.0),|a,r|(a.0+r[k].ch,a.1+r[k].cq));
   println!("{:24} hit {:5.1}%  vs checked credit {:+5.2} ±{:.2}  alive {:6.0} tokens {:4.0} crit {:4.1}%  F={:.0} m={}",g.0,100.0*mean(&te,k),md,1.96*sd/n.sqrt(),al,tk,100.0*ch/cq.max(1.0),best[k].f/1000.0,best[k].m);}}}
