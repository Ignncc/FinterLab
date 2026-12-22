//! Headless check of the actual importer for private bug reports. No Horizon,
//! directory access or file uploads. Read a plan on stdin and write Sponge v3.
#![allow(dead_code)]
#[path="../../finterlab/src/blueprint.rs"] mod blueprint;
#[path="../../finterlab/src/format.rs"] mod format;
#[path="../../finterlab/src/gizmo.rs"] mod gizmo;
#[path="../../finterlab/src/scene.rs"] mod scene;
#[path="../../finterlab/src/placement.rs"] mod placement;
use std::{io::{Read,Write},collections::BTreeMap};
use scene::{Operation,Pose,Pos};
use blueprint::{Actor,Blueprint};
use placement::{World,Bounds,Task,History};

#[derive(Default)]
struct Map {
    blocks:BTreeMap<Pos,usize>,
    actors:BTreeMap<u128,Actor>,
    serial:u128,
}
impl World<usize> for Map {
    fn read(&self,p:Pos)->Option<usize>{Some(self.blocks.get(&p).copied().unwrap_or(0))}
    fn set(&mut self,p:Pos,s:usize)->bool{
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
    let mut history=History::<usize,u8>::default();
    let bounds=Bounds{player:[[-5.,-5.,-5.],[-4.,-4.,-4.]],border:[-3e7,-3e7,3e7,3e7]};
    let expected=c.cells(p).map(|(pos,m)|(pos,m+1)).collect::<BTreeMap<_,_>>();
    assert_eq!(expected.len(),c.count);
    let actors=c.actors.iter().map(|a|a.transform(p)).collect::<Result<Vec<_>,_>>()?;
    for op in [Operation::Check,Operation::Place,Operation::Undo,Operation::Redo] {
        let (blocks,items)=if matches!(op,Operation::Check|Operation::Place) {
            (expected.iter().map(|(&pos,&m)|(pos,m)).collect(),actors.clone())
        }else{(vec![],vec![])};
        let mut task=Task::new(&history,op,0,blocks,items).map_err(|e|format!("{e:?}"))?;
        while task.step(&mut history,&mut map,bounds,4096).map_err(|e|format!("{e:?}"))?.is_none(){}
        if matches!(op,Operation::Check|Operation::Undo){
            assert!(map.blocks.is_empty() && map.actors.is_empty());
        }else{
            assert_eq!(map.blocks,expected);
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
    let copy=Blueprint::unpack(&clip.pack())?;
    assert!(clip.same_blocks(&copy));
    for turn in 0..4 {for mirror in [false,true] {
        check(&copy,Pose::new([0;3],turn,mirror).unwrap().with_span(copy.span))?;
    }}
    let v=std::env::args().nth(2).ok_or("Missing DataVersion")?.parse().map_err(|_|"Invalid DataVersion")?;
    let bytes=format::encode(&copy,v)?;
    assert!(clip.same_blocks(&format::decode(&bytes,false)?));
    eprintln!("OK {:?} blocks={} palette={} actors={} skipped={} poses=8",clip.span,clip.count,
              clip.palette.len(),clip.actors.len(),clip.omitted);
    std::io::stdout().write_all(&bytes).map_err(|e|e.to_string())
}
