// Append to outline.rs in an isolated checkout (see docs/rendering.md).
#[test]
fn compare_outline(){
    use std::{sync::Arc,time::Instant};
    use crate::{scene::Pose,survival::Guide};
    for name in ["prueba-23","cubo-24","300k"] {
        let bytes=std::fs::read(format!("../dist/FinterLab-{name}.schem")).unwrap();
        let c=crate::format::decode(&bytes,false).unwrap();
        let mut g=Guide::new(c.into(),[0;3],(-64,2048)).unwrap();
        let c=g.view.clip.clone();
        let i=c.data.iter().position(|&id|id!=0).unwrap();
        let p=crate::blueprint::local(c.span,i);
        let pose=Pose::new([0;3],0,false).unwrap().with_span(c.span);
        let map=Mapping::new(pose,true);
        let [x,y,z]=c.span.map(f64::from);
        let mut camera=Camera{eye:[x/2.,y/2.,z+16.],min:[0.;3],frustum:None,solid:false};
        let prepare=|m,view|{
            let mut cache=Cache::default();
            let mut built=0;
            loop {
                let (_,s)=cache.stage(&c,m,camera,view,Options::default(),None,8192);
                built+=s.built;
                if s.pending==0 {break;}
            }
            (cache,built)
        };
        let t=Instant::now();
        let (mut cache,built)=prepare(map,Some(&g.view));
        let cold=t.elapsed().as_micros();
        let runs=cache.merged.len();
        let lines=cache.lines.len();
        let memory=cache.grid.as_ref().unwrap().1.storage_bytes()+cache.lines.capacity()*size_of::<WorldLine>()
            +(cache.batch.runs.capacity()+cache.merged.capacity()+cache.tiles.values().map(|v|v.runs.capacity()).sum::<usize>())*size_of::<Run>();
        let t=Instant::now();
        let (rotated,_)=prepare(Mapping::new(pose.rotated(1,1),false),None);
        std::hint::black_box(&rotated);
        let rotate=t.elapsed().as_micros();
        let vertices=2*lines;
        let t=Instant::now();
        for j in 1..=64 {
            camera.eye[0]+=0.02;
            if j==33 {camera.eye[2]=z/2.;}
            let (_,s)=cache.stage(&c,map,camera,Some(&g.view),Options::default(),None,8192);
            assert_eq!(s.built,0);
        }
        let pan=t.elapsed().as_nanos()/64;
        let inner=cache.lines.len();
        let calls=usize::from(lines>0)+usize::from(lines>4096);
        Arc::make_mut(&mut g.view.marks)[i]=Mark::Done;
        let n=cache.tiles.len();
        let t=Instant::now();
        cache.patch(&g.view,&[p]);
        let removed=n-cache.tiles.len();
        let (_,s)=cache.stage(&c,map,camera,Some(&g.view),Options::default(),None,8192);
        assert_eq!(s.built,0);
        println!("{name} cold_us={cold} sections={built} runs={runs} lines={lines} buffers_B={memory} rotate_us={rotate} pan_ns={pan} invalidated={removed} patch_us={} inner={inner} endpoints={vertices} batches={calls} rebuilt={}",t.elapsed().as_micros(),s.built);
    }
}
