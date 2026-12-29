//! A versioned, read-only guide checkpoint. Every record contains its exact
//! world identity as well as a stable file name. No runtime block IDs.
use crate::{blueprint::Blueprint,scene::Pose};
use flate2::{Compression,bufread::GzDecoder,write::GzEncoder};
use std::{io::{Read,Write},sync::Arc};

const MAGIC:&[u8]=b"FLAB-GUIDE\x01";
const WITH_NOTICES:&[u8]=b"FLAB-GUIDE\x02";
pub const MAX:usize=crate::blueprint::MAX_PLAN;
const BAD:&str="Guía guardada incompleta o incompatible.";

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct WorldKey { folder:String, dimension:String }
impl WorldKey {
    pub fn new(folder:&str,dimension:&str)->Option<Self> {
        if folder.is_empty() || dimension.is_empty() || !dimension.contains(':') ||
            folder.len()>4096 || dimension.len()>4096 || folder.chars().chain(dimension.chars()).any(char::is_control) {
            return None;
        }
        Some(Self{folder:folder.into(),dimension:dimension.into()})
    }
    pub fn path(&self)->String {
        // File-system-independent name. A collision is detected by decode
        // and cannot accidentally restore another world's checkpoint.
        let mut x=0xcbf29ce484222325u64;
        for bytes in [self.folder.as_bytes(),self.dimension.as_bytes()] {
            for b in (bytes.len() as u32).to_le_bytes().iter().chain(bytes) {
                x=(x^u64::from(*b)).wrapping_mul(0x100000001b3);
            }
        }
        format!("resume/{x:016x}.flab")
    }
}

#[derive(Clone)]
pub struct Snapshot {
    pub name:String,
    pub source:Option<Arc<Blueprint>>, // None is the built-in demo.
    pub pose:Pose,
    pub layer:Option<i32>,
}
impl Snapshot {
    pub fn same(&self,other:&Self)->bool {
        let source=match (&self.source,&other.source) {
            (Some(a),Some(b))=>Arc::ptr_eq(a,b),(None,None)=>true,_=>false,
        };
        source && self.pose==other.pose && self.layer==other.layer && self.name==other.name
    }
    fn span(&self)->[i32;3] {self.source.as_ref().map_or(crate::scene::EXTENTS, |b|b.span)}
    fn valid(&self)->bool {
        self.pose.span==self.span() && Pose::new(self.pose.min,self.pose.turn.into(),self.pose.mirrored).is_some() &&
            self.layer.is_none_or(|y|(0..self.pose.output_size()[1]).contains(&y)) &&
            self.name.len()<=4096 && !self.name.chars().any(char::is_control)
    }
}

fn put_text(bytes:&mut Vec<u8>,v:&str) {
    bytes.extend((v.len() as u32).to_le_bytes());
    bytes.extend(v.as_bytes());
}
fn take<'a>(r:&mut &'a [u8],n:usize)->Result<&'a [u8],&'static str> {
    let (a,b)=r.split_at_checked(n).ok_or(BAD)?;*r=b;Ok(a)
}
fn number(r:&mut &[u8])->Result<u32,&'static str> {
    Ok(u32::from_le_bytes(take(r,4)?.try_into().unwrap()))
}
fn get_text(r:&mut &[u8])->Result<String,&'static str> {
    let len=number(r)? as usize;
    if len>4096{return Err(BAD);}
    Ok(std::str::from_utf8(take(r,len)?).map_err(|_|BAD)?.into())
}

fn version(bytes:&mut &[u8])->Result<bool,&'static str> {
    match take(bytes,MAGIC.len())? {
        MAGIC=>Ok(false), WITH_NOTICES=>Ok(true), _=>Err(BAD),
    }
}
pub fn owner(mut bytes:&[u8])->Result<WorldKey,&'static str> {
    version(&mut bytes)?;
    let folder=get_text(&mut bytes)?;
    let dimension=get_text(&mut bytes)?;
    WorldKey::new(&folder,&dimension).ok_or(BAD)
}

pub fn encode(key:&WorldKey,s:&Snapshot)->Result<Vec<u8>,&'static str> {
    if !s.valid(){return Err(BAD);}
    let payload=if let Some(source)=&s.source {
        let raw=source.pack_limited(MAX)?;
        let mut z=GzEncoder::new(Vec::new(),Compression::fast());
        z.write_all(&raw).map_err(|_|BAD)?;
        z.finish().map_err(|_|BAD)?
    } else {Vec::new()};
    with_payload(key,s,&payload)
}

fn with_payload(key:&WorldKey,s:&Snapshot,payload:&[u8])->Result<Vec<u8>,&'static str> {
    let mut bytes=Vec::new();
    let notices=s.source.as_ref().filter(|c|c.skipped_blocks!=0 || c.skipped_regions!=0 ||
        c.adjusted_states!=0 || c.first_unknown.is_some());
    bytes.extend(if notices.is_some(){WITH_NOTICES}else{MAGIC});
    put_text(&mut bytes,&key.folder);
    put_text(&mut bytes,&key.dimension);
    put_text(&mut bytes,&s.name);
    for v in s.pose.min {bytes.extend(v.to_le_bytes());}
    bytes.extend([s.pose.turn,u8::from(s.pose.mirrored),u8::from(s.source.is_some())]);
    bytes.extend(s.layer.unwrap_or(-1).to_le_bytes());
    let (omitted,ignored)=s.source.as_ref().map_or((0,0),|b|(b.omitted,b.ignored));
    bytes.extend(u32::try_from(omitted).map_err(|_|BAD)?.to_le_bytes());
    bytes.extend(u32::try_from(ignored).map_err(|_|BAD)?.to_le_bytes());
    if let Some(c)=notices {
        for n in [c.skipped_blocks,c.skipped_regions,c.adjusted_states] {
            bytes.extend(u32::try_from(n).map_err(|_|BAD)?.to_le_bytes());
        }
        put_text(&mut bytes,c.first_unknown.as_deref().unwrap_or(""));
    }
    if bytes.len()+payload.len()>MAX{return Err(BAD);}
    bytes.extend(payload);Ok(bytes)
}

struct Record<'a> {
    name:String,pose:Pose,layer:Option<i32>,counts:[usize;5],example:Option<String>,payload:&'a [u8],
}
fn split<'a>(key:&WorldKey,mut bytes:&'a [u8])->Result<Record<'a>,&'static str> {
    if bytes.len()>MAX{return Err(BAD);}
    let extended=version(&mut bytes)?;
    let folder=get_text(&mut bytes)?;
    let dimension=get_text(&mut bytes)?;
    if key.folder!=folder || key.dimension!=dimension{return Err("La guía guardada pertenece a otro mundo o dimensión.");}
    let name=get_text(&mut bytes)?;
    let min=[number(&mut bytes)? as i32,number(&mut bytes)? as i32,number(&mut bytes)? as i32];
    let flags=take(&mut bytes,3)?;
    if flags[1]>1 || flags[2]>1{return Err(BAD);}
    let pose=Pose::new(min,flags[0].into(),flags[1]==1).ok_or(BAD)?;
    let layer=match number(&mut bytes)? as i32 {-1=>None,y if y>=0=>Some(y),_=>return Err(BAD)};
    let mut counts=[0;5];
    for n in &mut counts[..if extended {5}else{2}] {*n=number(&mut bytes)? as usize;}
    let example=if extended {
        let text=get_text(&mut bytes)?;
        if flags[2]==0 || text.len()>48 ||
            !text.bytes().all(|b|b.is_ascii_alphanumeric() || b":/_.-[]=,".contains(&b)) {return Err(BAD);}
        (!text.is_empty()).then_some(text)
    }else{None};
    if (flags[2]==1)==bytes.is_empty(){return Err(BAD);}
    Ok(Record{name,pose,layer,counts,example,payload:bytes})
}

pub fn decode(key:&WorldKey,bytes:&[u8])->Result<Snapshot,&'static str> {
    let Record{name,mut pose,layer,counts,example,payload}=split(key,bytes)?;
    let source=if payload.is_empty(){
        if counts!=[0;5]{return Err(BAD);}
        None
    }else{
        let mut z=GzDecoder::new(payload).take(MAX as u64+1);
        let mut raw=Vec::new();
        z.read_to_end(&mut raw).map_err(|_|BAD)?;
        if raw.len()>MAX || !z.into_inner().into_inner().is_empty(){return Err(BAD);}
        let mut clip=Blueprint::unpack(&raw)?;
        [clip.omitted,clip.ignored,clip.skipped_blocks,clip.skipped_regions,clip.adjusted_states]=counts;
        clip.first_unknown=example;
        pose=pose.with_span(clip.span);
        Some(Arc::new(clip))
    };
    let s=Snapshot{name,source,pose,layer};
    if !s.valid(){return Err(BAD);}
    Ok(s)
}

// Layer-only updates reuse the compressed plan, so a Page Up doesn't
// recompress a large clipboard. The caller validates the source identity.
pub fn relayer(key:&WorldKey,s:&Snapshot,previous:&[u8])->Result<Vec<u8>,&'static str> {
    if !s.valid(){return Err(BAD);}
    with_payload(key,s,split(key,previous)?.payload)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(world:&str,dimension:&str)->WorldKey {WorldKey::new(world,dimension).unwrap()}
    fn fixture()->Snapshot {
        let mut b=Blueprint::new([3,2,1],vec!["minecraft:oak_log[axis=x]".into(),"minecraft:glass".into()],
            vec![1,0,2,2,1,0]).unwrap();
        b.omitted=2;b.ignored=3;
        Snapshot{name:"Mi casa".into(),pose:Pose::new([-127,70,24],3,true).unwrap().with_span(b.span),
            source:Some(Arc::new(b)),layer:Some(1)}
    }

    #[test]
    fn each_save_folder_and_dimension_has_a_separate_key() {
        let a=key("Casa","minecraft:overworld");
        assert_ne!(a.path(),key("Casa 2","minecraft:overworld").path());
        assert_ne!(a.path(),key("Casa","minecraft:the_nether").path());
        assert!(WorldKey::new("","minecraft:overworld").is_none());
        let escaped=key("Mi mundo / pruebas","mymod:foo/bar").path();
        assert!(escaped.starts_with("resume/") && escaped.ends_with(".flab"));
        assert_eq!(escaped.matches('/').count(),1);
    }

    #[test]
    fn roundtrip_preserves_transform_source_layer_and_not_live_marks() {
        let key=key("Mundo ñ","minecraft:overworld");
        let s=fixture();
        let bytes=encode(&key,&s).unwrap();
        assert_eq!(owner(&bytes).unwrap(),key);
        let out=decode(&key,&bytes).unwrap();
        assert_eq!(s.pose,out.pose);assert_eq!(s.layer,out.layer);assert_eq!(s.name,out.name);
        let a=s.source.as_ref().unwrap();let b=out.source.as_ref().unwrap();
        assert!(a.same_blocks(b));
        assert_eq!((b.omitted,b.ignored),(2,3));
        let mut changed=s.clone();changed.layer=None;
        let bytes2=relayer(&key,&changed,&bytes).unwrap();
        assert!(bytes.starts_with(MAGIC));
        assert_eq!(split(&key,&bytes).unwrap().payload,split(&key,&bytes2).unwrap().payload);
        assert_eq!(decode(&key,&bytes2).unwrap().layer,None);
    }

    #[test]
    fn partial_import_notices_survive_relayer_and_corruption_is_rejected() {
        let k=key("Casa","minecraft:overworld");
        let mut s=fixture();
        let b=Arc::make_mut(s.source.as_mut().unwrap());
        b.skipped_blocks=3;b.skipped_regions=1;b.adjusted_states=5;b.first_unknown=Some("mod:tile".into());
        let notice=b.cargo_notice(crate::lang::Language::Spanish);
        let mut bytes=encode(&k,&s).unwrap();
        assert!(bytes.starts_with(WITH_NOTICES));
        assert_eq!(owner(&bytes).unwrap(),k);
        s.layer=None;
        let changed=relayer(&k,&s,&bytes).unwrap();
        let restored=decode(&k,&changed).unwrap().source.unwrap();
        assert_eq!(restored.cargo_notice(crate::lang::Language::Spanish),notice);
        assert!(restored.cargo_notice(crate::lang::Language::English).contains("blocks skipped"));
        let end=bytes.len()-split(&k,&bytes).unwrap().payload.len();
        for n in 0..=end {assert!(decode(&k,&bytes[..n]).is_err());}
        bytes[end-1]=b'\n';
        assert!(decode(&k,&bytes).is_err());
    }
    #[test]
    fn demo_and_bad_or_cross_world_records() {
        let k=key("Casa","minecraft:overworld");
        let s=Snapshot{name:"Arco de prueba".into(),source:None,pose:Pose::new([10,64,20],2,false).unwrap(),layer:None};
        let bytes=encode(&k,&s).unwrap();
        assert!(decode(&k,&bytes).unwrap().source.is_none());
        assert!(decode(&key("Casa","minecraft:the_end"),&bytes).is_err());
        assert!(decode(&key("Otro","minecraft:overworld"),&bytes).is_err());
        for end in 0..bytes.len() {assert!(decode(&k,&bytes[..end]).is_err());}
        let mut s=fixture();s.layer=Some(99);assert!(encode(&k,&s).is_err());
        let mut invalid=encode(&k,&fixture()).unwrap();
        let header_len=invalid.len()-split(&k,&invalid).unwrap().payload.len();
        assert!(decode(&k,&invalid[..header_len]).is_err());
        invalid.push(42);
        assert!(decode(&k,&invalid).is_err());
    }
}
