//! Isolated CPU benchmark. Run with rustc --cfg test -O --edition=2024.
//! Uses the production section cache; no game assets, display or GPU required.
#![allow(dead_code,unused_imports)]
#[path="../finterlab/src/blueprint.rs"] mod blueprint;
#[path="../finterlab/src/lang.rs"] mod lang;
#[path="../finterlab/src/gizmo.rs"] mod gizmo;
#[path="../finterlab/src/scene.rs"] mod scene;
#[path="../finterlab/src/survival.rs"] mod survival;
#[path="../finterlab/src/sections.rs"] mod sections;
use blueprint::Blueprint;
use scene::{Pos,Pose};
use sections::{Camera,Frustum,Geometry,Grid,Mapping,Shape};
use std::{hint::black_box,time::Instant};

fn camera(eye:[f64;3],solid:bool)->Camera {
    let f=1./35_f32.to_radians().tan();
    let projection=[f,0.,0.,0., 0.,f,0.,0., 0.,0.,0.0001,-1., 0.,0.,0.05,0.];
    let view=[1.,0.,0.,0., 0.,1.,0.,0., 0.,0.,1.,0., 0.,0.,0.,1.];
    Camera{eye,min:[0.;3],solid,frustum:Frustum::new(&view,&projection)}
}

fn measure(span:Pos,side:i32,solid:bool,eye:[f64;3],sparse:bool) {
    let mut cells=vec![1;blueprint::volume(span).unwrap()];
    if sparse {
        for (i,id) in cells.iter_mut().enumerate() {*id=u16::from(i%97==0);}
    }
    let clip=Blueprint::new(span,vec!["minecraft:stone".into()],cells).unwrap();
    let geo=Geometry{clip:&clip,shapes:&[Shape::Full],guide:None,hidden:&[],faces:true};
    let map=Mapping::new(Pose::new([0;3],0,false).unwrap().with_span(span),false);
    let cam=camera(eye,solid);
    let mut builds=vec![];
    let mut visits=vec![];
    let mut result=None;
    // Recreate the cache seven times and move the camera through a raster
    // of 64 positions each time. Result counts use the stationary centre.
    for _ in 0..7 {
        let t=Instant::now();
        let mut grid=Grid::new(span,None,side);
        let mut steps=0;
        loop {
            steps+=1;
            // Warm every section, including those the pan may reveal later.
            let s=grid.visit(&geo,map,Camera{frustum:None,..cam},16384,|p,i,m|{black_box((p,i,m));});
            if s.pending==0 {break;}
            assert!(s.built>0);
        }
        builds.push(t.elapsed().as_micros());
        for x in -32..32 {
            let mut pan=cam;
            pan.eye[0]+=f64::from(x);
            let t=Instant::now();
            let stats=grid.visit(&geo,map,black_box(pan),16384,|p,i,m|{black_box((p,i,m));});
            visits.push(t.elapsed().as_nanos());
            assert_eq!(stats.built,0);
            assert_eq!(stats.interior+stats.outside+stats.submitted+stats.back+stats.sampled,clip.count);
        }
        let mut faces=0;
        let stats=grid.visit(&geo,map,cam,16384,|_,_,mask|faces+=6-mask.count_ones());
        result=Some((stats,faces,grid.storage_bytes(),steps));
    }
    builds.sort_unstable();
    visits.sort_unstable();
    let (stats,faces,bytes,steps)=result.unwrap();
    println!("{span:?} side={side} solid={solid} sparse={sparse} passes={steps} cold_us={} pan_ns={} p95_ns={} cache_B={bytes} instances={} cube_faces={faces} quad_vertices={} outside={} partial={}",
        builds[3],visits[visits.len()/2],visits[visits.len()*95/100],stats.submitted,faces*4,stats.outside,stats.sampled);
    if span==[24;3] {
        assert_eq!((stats.submitted,faces),if solid {(576,576)}else{(3176,3456)});
    }
}
// Warm the normal preview once. Apply the server's maximum batch of simple
// writes (4096 work units / 4) and render with the placement visibility path.
fn measure_placement(){
    let span=[100,30,100];
    let clip=Blueprint::new(span,vec!["minecraft:stone".into()],vec![1;300_000]).unwrap();
    let map=Mapping::new(Pose::new([0;3],0,false).unwrap().with_span(span),false);
    let cam=camera([50.,15.,185.],true);
    let mut grid=Grid::new(span,None,sections::SIDE);
    let geo=Geometry{clip:&clip,shapes:&[Shape::Full],guide:None,hidden:&[],faces:true};
    while grid.visit(&geo,map,cam,16384,|_,_,_|{}).pending>0 {}
    let mut bits=vec![0u64;clip.data.len().div_ceil(64)];
    let mut changed=Vec::with_capacity(1024);
    let mut timings=vec![];
    for start in (0..clip.count).step_by(1024) {
        let end=(start+1024).min(clip.count);
        let t=Instant::now();
        changed.clear();
        for i in start..end {
            bits[i/64]|=1<<(i%64);
            changed.push(blueprint::local(span,i));
        }
        let geo=Geometry{hidden:&bits,..geo};
        grid.patch(&geo,&changed);
        let stats=grid.visit(&geo,map,cam,16384,|p,i,m|{black_box((p,i,m));});
        timings.push(t.elapsed().as_nanos());
        assert_eq!((stats.built,stats.pending,stats.sampled),(0,0,0));
        assert_eq!(stats.interior+stats.outside+stats.submitted+stats.back,clip.count-end);
    }
    timings.sort_unstable();
    println!("placement blocks={} batches={} patch_visit_ns={} p95_ns={} hidden_B={} rebuilt=0",
        clip.count,timings.len(),timings[timings.len()/2],timings[timings.len()*95/100],bits.capacity()*8);
}
fn main(){
    for side in [8,16,32] {
        measure([24;3],side,true,[12.,12.,55.],false);
        measure([24;3],side,false,[12.,12.,55.],false);
        measure([100,30,100],side,true,[50.,15.,185.],false);
        measure([100,30,100],side,true,[50.,15.,185.],true);
        measure([1024,64,1],side,true,[512.,32.,24.],false);
        measure([128;3],side,true,[64.,64.,240.],false);
    }
    measure_placement();
}
