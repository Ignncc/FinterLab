//! Headless check of the actual importer for private bug reports. No Horizon,
//! directory access or file uploads. Read a plan on stdin and write Sponge v3.
#![allow(dead_code)]
#[path="../../finterlab/src/lang.rs"] mod lang;
#[path="../../finterlab/src/blueprint.rs"] mod blueprint;
#[path="../../finterlab/src/format.rs"] mod format;
#[path="../../finterlab/src/gizmo.rs"] mod gizmo;
#[path="../../finterlab/src/scene.rs"] mod scene;
#[path="../../finterlab/src/placement.rs"] mod placement;
use std::{io::{Read,Write},collections::BTreeMap};
#[path="../../finterlab/src/survival.rs"] mod survival;
#[path="../../finterlab/src/resume_data.rs"] mod resume_data;
use scene::{Operation,Pose,Pos};
use blueprint::{Actor,Blueprint,Cargo};
use placement::{World,Bounds,Task,History};

#[test]
fn universal_plan() {
    let clip=format::decode(include_bytes!("FinterLab-Test.schem"),false).unwrap();
    assert_eq!((clip.count,clip.ignored,clip.span),(16,0,[7,2,3]));
    assert_eq!(clip.data.iter().filter(|&&id|id!=0).count(),16);
    let mut guide=survival::Guide::new(clip.into(),[0;3],(-64,384)).unwrap();
    guide.scan(|_,expected|survival::compare(expected,"minecraft:air"));
    assert_eq!((guide.total.unknown,guide.total.done,guide.total.wrong),(0,0,0));
    guide.scan(|_,expected|survival::compare(expected,expected));
    assert_eq!(guide.total.done,16);
    guide.change(1);
    assert_eq!(guide.current().done,12);
    guide.change(1);
    assert_eq!(guide.current().done,4);
}

#[derive(Default)]
struct Map {
    blocks:BTreeMap<Pos,usize>,
    actors:BTreeMap<u128,Actor>,
    serial:u128,
    cargo:BTreeMap<Pos,Cargo>,
}
impl World<usize,Cargo> for Map {
    fn metadata(&self,p:Pos,_:usize)->placement::Result<Option<Cargo>>{Ok(self.cargo.get(&p).cloned())}
    fn restore(&mut self,p:Pos,c:&Cargo)->bool {self.cargo.insert(p,c.clone());true}
    fn load_cargo(&mut self,p:Pos,c:&Cargo)->usize {self.cargo.insert(p,c.clone());0}
    fn read(&self,p:Pos)->Option<usize>{Some(self.blocks.get(&p).copied().unwrap_or(0))}
    fn set(&mut self,p:Pos,s:usize)->bool{
        self.cargo.remove(&p);
        if s==0 {self.blocks.remove(&p);} else {self.blocks.insert(p,s);}
        true
    }
    fn air(&self,s:usize)->bool{s==0}
    fn spawn(&mut self,a:&Actor)->Option<u128>{
        self.serial+=1;
        self.actors.insert(self.serial,a.clone());
        Some(self.serial)
    }
    fn remove(&mut self,id:u128)->bool{self.actors.remove(&id).is_some()}
}
fn check(c:&Blueprint,p:Pose)->Result<(),String> {
    let mut map=Map::default();
    let mut history=History::<usize,u8,Cargo>::default();
    let bounds=Bounds{player:[[-5.,-5.,-5.],[-4.,-4.,-4.]],border:[-3e7,-3e7,3e7,3e7],height:[i32::MIN,i32::MAX]};
    let expected=c.cells(p).map(|(pos,m)|(pos,m+1)).collect::<BTreeMap<_,_>>();
    assert_eq!(expected.len(),c.count);
    let cargo=c.contents(p);
    if let Some(pos)=expected.keys().next(){map.blocks.insert(*pos,usize::MAX);}
    let initial=map.blocks.clone();
    let actors=c.actors.iter().map(|a|a.transform(p)).collect::<Result<Vec<_>,_>>()?;
    for op in [Operation::Check,Operation::Place,Operation::Undo,Operation::Redo] {
        let (blocks,items)=if matches!(op,Operation::Check|Operation::Place) {
            (expected.iter().map(|(&pos,&m)|(pos,m)).collect(),actors.clone())
        }else{(vec![],vec![])};
        let mut task=Task::new(&history,op,0,blocks,items).map_err(|e|format!("{e:?}"))?;
        if matches!(op,Operation::Check|Operation::Place) {
            task.overlay=true;task.cargo=cargo.clone();
        }
        while task.step(&mut history,&mut map,bounds,4096).map_err(|e|format!("{e:?}"))?.is_none(){}
        if matches!(op,Operation::Check|Operation::Undo){
            assert!(map.blocks==initial && map.actors.is_empty() && map.cargo.is_empty());
        }else{
            assert_eq!(map.blocks,expected);
            assert_eq!(map.cargo,cargo);
            assert!(map.actors.values().eq(actors.iter()));
        }
    }
    Ok(())
}
fn main()->Result<(),String>{
    let mut input=Vec::new();
    std::io::stdin().take(format::FILE_MAX as u64+1).read_to_end(&mut input).map_err(|e|e.to_string())?;
    let lite=std::env::args().nth(1).as_deref()==Some("litematic");
    let clip=format::decode(&input,lite)?;
    let copy=Blueprint::unpack(&clip.pack_limited(blueprint::MAX_PLAN)?)?;
    assert!(clip.same_blocks(&copy));
    for turn in 0..4 {for mirror in [false,true] {
        check(&copy,Pose::new([0;3],turn,mirror).unwrap().with_span(copy.span))?;
    }}
    // Simulate a manual build of this exact file, with no server/editor bridge.
    if copy.count>0 {
        let mut g=survival::Guide::new(std::sync::Arc::new(copy.clone()),[0;3],(0,copy.span[1]))?;
        g.change(0);
        let limit=copy.data.len().div_ceil(8192)+copy.count.div_ceil(192)+2;
        for mark in [survival::Mark::Missing,survival::Mark::Done] {
            for _ in 0..limit {
                g.scan(|p,state|{
                    let id=copy.data[blueprint::index(copy.span,p)];
                    assert_eq!(copy.palette[id as usize-1],state);
                    mark
                });
                if g.total.unknown==0 && (mark==survival::Mark::Missing || g.total.done==copy.count){break;}
            }
            assert_eq!(g.total.unknown,0);
            if mark==survival::Mark::Missing {assert_eq!(g.total.done,0);}
            else {assert_eq!(g.total.done,copy.count);assert!(g.stock.all.iter().all(|m|m.pending()==0));}
        }
        eprintln!("survival={}/{}",g.total.done,g.total.total);
    }
    let v=std::env::args().nth(2).ok_or("Missing DataVersion")?.parse().map_err(|_|"Invalid DataVersion")?;
    let bytes=format::encode(&copy,v)?;
    assert!(clip.same_blocks(&format::decode(&bytes,false)?));
    eprintln!("containers={} ignored={}",clip.cargo.len(),clip.ignored);
    if clip.skipped_regions>0 {eprintln!("skipped_regions={}",clip.skipped_regions);}
    eprintln!("OK {:?} blocks={} palette={} actors={} skipped={} poses=8",clip.span,clip.count,
              clip.palette.len(),clip.actors.len(),clip.omitted);
    std::io::stdout().write_all(&bytes).map_err(|e|e.to_string())
}
