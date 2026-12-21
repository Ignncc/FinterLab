//! Bounded Java edition NBT. Import only the portable subset of entity data.
use std::{collections::BTreeMap,io::{Read,Write}};
use flate2::{bufread::GzDecoder,write::GzEncoder,Compression};
use crate::blueprint::{Actor,Blueprint,volume,NAME,PARTS,FLAGS};

pub const FILE_MAX:usize=16*1024*1024;
const DECODED:usize=64*1024*1024;
const BAD:&str="Archivo NBT incompleto o incompatible.";
const EXTRA:&str="El plano contiene datos de bloque o eventos pendientes que no se pueden conservar.";
const LARGE:&str="Archivo demasiado grande o complejo para FinterLab.";
type Result<T>=std::result::Result<T,&'static str>;
type Fields=BTreeMap<String,Tag>;

enum Tag {
    Num(i32), Real(f64), Text(String), Bytes(Vec<u8>), Longs(Vec<u64>),
    List(Vec<Tag>), Map(Fields), Other,
}
impl Tag {
    fn map(&self)->Result<&Fields> {if let Self::Map(m)=self {Ok(m)} else {Err(BAD)}}
    fn num(&self)->Result<i32> {if let Self::Num(n)=self {Ok(*n)} else {Err(BAD)}}
    fn text(&self)->Result<&str> {if let Self::Text(t)=self {Ok(t)} else {Err(BAD)}}
}
fn get<'a>(m:&'a Fields,key:&str)->Result<&'a Tag> {m.get(key).ok_or(BAD)}
fn simple(m:&Fields)->Result<()> {
    for key in ["TileEntities","BlockEntities","PendingBlockTicks","PendingFluidTicks"] {
        if let Some(t)=m.get(key) {
            if !matches!(t,Tag::List(v) if v.is_empty()) {return Err(EXTRA);}
        }
    }
    Ok(())
}

struct Reader<'a> {rest:&'a [u8],budget:usize}
impl<'a> Reader<'a> {
    fn take(&mut self,n:usize)->Result<&'a [u8]> {
        let (head,rest)=self.rest.split_at_checked(n).ok_or(BAD)?;
        self.rest=rest;
        Ok(head)
    }
    fn byte(&mut self)->Result<u8> {Ok(self.take(1)?[0])}
    fn short(&mut self)->Result<u16> {Ok(u16::from_be_bytes(self.take(2)?.try_into().unwrap()))}
    fn int(&mut self)->Result<i32> {Ok(i32::from_be_bytes(self.take(4)?.try_into().unwrap()))}
    fn len(&mut self)->Result<usize> {usize::try_from(self.int()?).map_err(|_|BAD)}
    fn text(&mut self)->Result<String> {
        let n=self.short()? as usize;
        Ok(std::str::from_utf8(self.take(n)?).map_err(|_|BAD)?.to_owned())
    }
    fn read(&mut self,t:u8,depth:u8)->Result<Tag> {
        if depth>16 || self.budget==0 {return Err(LARGE);}
        self.budget-=1;
        Ok(match t {
            1=>Tag::Num(self.byte()? as i8 as i32),
            2=>Tag::Num(self.short()? as i16 as i32),
            3=>Tag::Num(self.int()?),
            4=>{self.take(8)?;Tag::Other}
            5=>Tag::Real(f32::from_be_bytes(self.take(4)?.try_into().unwrap()) as f64),
            6=>Tag::Real(f64::from_be_bytes(self.take(8)?.try_into().unwrap())),
            7=>{let n=self.len()?;Tag::Bytes(self.take(n)?.to_vec())}
            8=>Tag::Text(self.text()?),
            9=>{
                let kind=self.byte()?;
                let n=self.len()?;
                if n>self.budget {return Err(LARGE);}
                let mut v=Vec::new();
                for _ in 0..n {v.push(self.read(kind,depth+1)?);}
                Tag::List(v)
            }
            10=>{
                let mut m=Fields::new();
                loop {
                    let kind=self.byte()?;
                    if kind==0 {break;}
                    let key=self.text()?;
                    if m.insert(key,self.read(kind,depth+1)?).is_some(){return Err(BAD);}
                }
                Tag::Map(m)
            }
            11=>{let n=self.len()?;self.take(n.checked_mul(4).ok_or(BAD)?)?;Tag::Other}
            12=>{
                let n=self.len()?;
                let v=self.take(n.checked_mul(8).ok_or(BAD)?)?.chunks_exact(8)
                    .map(|b|u64::from_be_bytes(b.try_into().unwrap())).collect();
                Tag::Longs(v)
            }
            _=>return Err(BAD),
        })
    }
}

fn vector<const N:usize>(field:&Tag)->Result<[f64;N]> {
    let Tag::List(list)=field else {return Err(BAD)};
    if list.len()!=N {return Err(BAD);}
    let mut v=[0.;N];
    for (i,t) in list.iter().enumerate() {
        v[i]=match t {Tag::Real(x) if x.is_finite()=>*x,Tag::Num(x)=>*x as f64,_=>return Err(BAD)};
    }
    Ok(v)
}
fn actors(m:&Fields,offset:[f64;3])->Result<(Vec<Actor>,usize)> {
    let Some(entries)=m.get("Entities") else {return Ok((vec![],0))};
    let Tag::List(entries)=entries else {return Err(BAD)};
    let mut actors=Vec::new();
    for entry in entries {
        let outer=entry.map()?;
        let data=outer.get("Data").or_else(||outer.get("EntityData")).map(Tag::map).transpose()?.unwrap_or(outer);
        let id=outer.get("Id").or_else(||outer.get("id")).or_else(||data.get("id")).ok_or(BAD)?.text()?;
        if !Actor::supported(id){continue;}
        let raw=vector::<3>(outer.get("Pos").or_else(||data.get("Pos")).ok_or(BAD)?)?;
        let pos=std::array::from_fn(|i|raw[i]+offset[i]);
        let rot=data.get("Rotation").map(vector::<2>).transpose()?.unwrap_or_default().map(|v|v as f32);
        let mut flags=0;
        for (i,key) in FLAGS.iter().enumerate() {
            if let Some(v)=data.get(*key) {if v.num()?!=0 {flags|=1<<i;}}
        }
        let pose=if id=="minecraft:armor_stand" && data.contains_key("Pose") {
            let fields=data["Pose"].map()?;
            let mut p=[[0.,0.,0.],[0.,0.,0.],[-10.,0.,-10.],[-15.,0.,10.],[-1.,0.,-1.],[1.,0.,1.]];
            for (i,k) in PARTS.iter().enumerate() {
                if let Some(v)=fields.get(*k){p[i]=vector::<3>(v)?.map(|x|x as f32);}
            }
            Some(p)
        } else {None};
        actors.push(Actor{kind:id.to_owned(),pos,rot,flags,pose});
    }
    let omitted=entries.len()-actors.len();
    Ok((actors,omitted))
}

fn sponge(m:&Fields)->Result<Blueprint> {
    let m=match m.get("Schematic"){Some(t)=>t.map()?,None=>m};
    simple(m)?;
    let span=[get(m,"Width")?.num()?,get(m,"Height")?.num()?,get(m,"Length")?.num()?];
    let count=volume(span)?;
    let (blocks,key)=match get(m,"Version")?.num()? {
        2=>(m,"BlockData"),3=>(get(m,"Blocks")?.map()?,"Data"),
        _=>return Err("Usa un archivo Sponge .schem v2 o v3."),
    };
    simple(blocks)?;
    let mut palette=BTreeMap::new();
    for (name,id) in get(blocks,"Palette")?.map()? {
        let id=id.num()?;
        if name.len()>NAME || id<0 || palette.insert(id,name).is_some() {return Err(BAD);}
    }
    let Tag::Bytes(data)=get(blocks,key)? else {return Err(BAD)};
    let mut bytes=data.iter().copied();
    if count>data.len(){return Err(BAD);}
    let (actors,omitted)=actors(m,[0.;3])?;
    let states=(0..count).map(|_| {
        let mut id=0_i32;
        for shift in (0..=28).step_by(7) {
            let b=bytes.next().ok_or(BAD)?;
            if shift==28 && b>7 {return Err(BAD);}
            id|=i32::from(b&127)<<shift;
            if b<128 {break;}
        }
        Ok(palette.get(&id).ok_or(BAD)?.as_str())
    });
    let clip=Blueprint::indexed(span,states,actors,omitted)?;
    if bytes.next().is_some(){return Err(BAD);}
    Ok(clip)
}

fn litematic(m:&Fields)->Result<Blueprint> {
    let regions=get(m,"Regions")?.map()?;
    if regions.len()!=1 {return Err("Elige un .litematic con una sola región.");}
    let r=regions.values().next().ok_or(BAD)?.map()?;
    simple(r)?;
    let dims=get(r,"Size")?.map()?;
    let dim=|key:&str|get(dims,key)?.num()?.checked_abs().ok_or(BAD);
    let span=[dim("x")?,dim("y")?,dim("z")?];
    let count=volume(span)?;
    let Tag::List(entries)=get(r,"BlockStatePalette")? else {return Err(BAD)};
    let Tag::Longs(words)=get(r,"BlockStates")? else {return Err(BAD)};
    if entries.is_empty(){return Err(BAD);}
    let mut palette=Vec::new();
    for state in entries {
        let fields=state.map()?;
        let mut name=get(fields,"Name")?.text()?.to_string();
        if let Some(props)=fields.get("Properties") {
            let mut pairs=Vec::new();
            for (k,v) in props.map()? {pairs.push(format!("{k}={}",v.text()?));}
            if !pairs.is_empty() {name.push_str(&format!("[{}]",pairs.join(",")));}
        }
        if name.len()>NAME {return Err(BAD);}
        palette.push(name);
    }
    let bits=((usize::BITS-(palette.len()-1).leading_zeros()) as usize).max(2);
    if words.len()!=count.checked_mul(bits).ok_or(BAD)?.div_ceil(64){return Err(BAD);}
    let names=(0..count).map(|i| {
        let (j,s)=(i*bits/64,i*bits%64);
        let mut id=words[j]>>s;
        if s+bits>64 {id|=words[j+1]<<(64-s);}
        let id=(id&((1<<bits)-1)) as usize;
        Ok(palette.get(id).ok_or(BAD)?.as_str())
    });
    // Litematica stores entity offsets from the first (signed) corner.
    let mut offset=[0.;3];
    for (i,k) in ["x","y","z"].iter().enumerate() {
        if get(dims,k)?.num()?<0 {offset[i]=(span[i]-1) as f64;}
    }
    let (actors,omitted)=actors(r,offset)?;
    Blueprint::indexed(span,names,actors,omitted)
}

pub fn decode(input:&[u8],lite:bool)->Result<Blueprint> {
    if input.len()>FILE_MAX {return Err(LARGE);}
    let mut buf=Vec::new();
    let rest=if input.starts_with(&[31,139]) {
        let mut gz=GzDecoder::new(input);
        (&mut gz).take(DECODED as u64+1).read_to_end(&mut buf).map_err(|_|BAD)?;
        if buf.len()>DECODED {return Err(LARGE);}
        if !gz.into_inner().is_empty(){return Err(BAD);}
        &buf[..]
    } else {input};
    let mut reader=Reader{rest,budget:262144};
    if reader.byte()?!=10 {return Err(BAD);}
    reader.text()?;
    let root=reader.read(10,0)?;
    if !reader.rest.is_empty(){return Err(BAD);}
    if lite {litematic(root.map()?)} else {sponge(root.map()?)}
}

fn string(out:&mut Vec<u8>,s:&str) {
    out.extend_from_slice(&(s.len() as u16).to_be_bytes());
    out.extend_from_slice(s.as_bytes());
}
fn tag(out:&mut Vec<u8>,t:u8,key:&str) {out.push(t);string(out,key);}
fn int(out:&mut Vec<u8>,key:&str,n:i32) {tag(out,3,key);out.extend_from_slice(&n.to_be_bytes());}
pub fn encode(clip:&Blueprint,version:i32)->Result<Vec<u8>> {
    let mut out=Vec::new();
    tag(&mut out,10,"");
    tag(&mut out,10,"Schematic");
    int(&mut out,"Version",3);
    int(&mut out,"DataVersion",version);
    for (key,n) in ["Width","Height","Length"].into_iter().zip(clip.span) {
        tag(&mut out,2,key);
        out.extend_from_slice(&i16::try_from(n).map_err(|_|"Sponge admite hasta 32767 por eje.")?.to_be_bytes());
    }
    tag(&mut out,10,"Blocks");
    tag(&mut out,10,"Palette");
    int(&mut out,"minecraft:air",0);
    for (i,name) in clip.palette.iter().enumerate(){int(&mut out,name,i as i32+1);}
    out.push(0);
    tag(&mut out,7,"Data");
    let start=out.len();
    out.extend([0;4]);
    for &cell in &clip.data {
        let mut v=cell;
        while v>=128 {out.push((v as u8 & 127)|128);v>>=7;}
        out.push(v as u8);
    }
    let len=i32::try_from(out.len()-start-4).map_err(|_|LARGE)?;
    out[start..start+4].copy_from_slice(&len.to_be_bytes());
    out.push(0);
    tag(&mut out,9,"Entities");out.push(10);out.extend((clip.actors.len() as i32).to_be_bytes());
    for a in &clip.actors {
        tag(&mut out,8,"Id");string(&mut out,&a.kind);
        tag(&mut out,9,"Pos");out.extend([6,0,0,0,3]);
        for x in a.pos {out.extend(x.to_be_bytes());}
        tag(&mut out,10,"Data");
        tag(&mut out,9,"Rotation");out.extend([5,0,0,0,2]);
        for x in a.rot {out.extend(x.to_be_bytes());}
        for (i,key) in FLAGS.iter().enumerate() {
            if a.flags & (1<<i)!=0 {tag(&mut out,1,key);out.push(1);}
        }
        if let Some(parts)=a.pose {
            tag(&mut out,10,"Pose");
            for (key,angles) in PARTS.iter().zip(parts) {
                tag(&mut out,9,key);out.extend([5,0,0,0,3]);
                for f in angles {out.extend(f.to_be_bytes());}
            }
            out.push(0);
        }
        out.extend([0,0]);
    }
    out.extend([0,0]);
    if out.len()>DECODED {return Err(LARGE);}
    let mut gz=GzEncoder::new(Vec::new(),Compression::fast());
    gz.write_all(&out).map_err(|_|BAD)?;
    gz.finish().map_err(|_|BAD)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gzip_v3_preserves_namespaces_holes_and_properties() {
        let clip=Blueprint::new([2,2,1],vec!["custom:tile".into(),"minecraft:oak_log[axis=z]".into()],vec![0,2,2,1]).unwrap();
        let mut bytes=encode(&clip,4000).unwrap();
        let decoded=decode(&bytes,false).unwrap();
        assert!(clip.same_blocks(&decoded));
        assert_ne!(clip.palette,decoded.palette);
        let mut wrong=decoded.clone();
        wrong.data.swap(0,1);
        assert!(!clip.same_blocks(&wrong));
        for turn in 0..24 {
            let p=crate::scene::Pose::new([0;3],turn,true).unwrap();
            let rotated=clip.oriented(p,clip.palette.clone()).unwrap();
            let saved=encode(&rotated,4000).unwrap();
            assert!(rotated.same_blocks(&decode(&saved,false).unwrap()));
        }
        assert!(decode(&bytes,true).is_err());
        bytes.pop();
        assert!(decode(&bytes,false).is_err());
    }
    #[test]
    fn sponge_v2_noncontiguous_varints_and_truncation() {
        let mut v=Vec::new();
        tag(&mut v,10,"Schematic");
        int(&mut v,"Version",2);
        for k in ["Width","Height","Length"] {tag(&mut v,2,k);v.extend([0,1]);}
        tag(&mut v,10,"Palette");int(&mut v,"minecraft:bricks",130);v.push(0);
        tag(&mut v,7,"BlockData");v.extend([0,0,0,2,130,1,0]);
        assert_eq!(decode(&v,false).unwrap().palette,["minecraft:bricks"]);
        for i in 0..v.len(){assert!(decode(&v[..i],false).is_err());}
        v.pop();
        tag(&mut v,9,"BlockEntities");v.extend([10,0,0,0,1,0,0]);
        assert_eq!(decode(&v,false),Err(EXTRA));
    }
    #[test]
    fn litematic_crosses_bit_63_and_handles_negative_extents() {
        let mut v=Vec::new();
        for k in ["","Regions","Build","Size"] {tag(&mut v,10,k);}
        int(&mut v,"x",-22);int(&mut v,"y",1);int(&mut v,"z",1);v.push(0);
        tag(&mut v,9,"BlockStatePalette");v.extend([10,0,0,0,6]);
        for n in ["air","stone","bricks","glass","sand","oak_log"] {
            tag(&mut v,8,"Name");string(&mut v,&format!("minecraft:{n}"));
            if n=="oak_log" {tag(&mut v,10,"Properties");tag(&mut v,8,"axis");string(&mut v,"x");v.push(0);}
            v.push(0);
        }
        tag(&mut v,12,"BlockStates");v.extend([0,0,0,2]);
        v.extend((1u64<<63).to_be_bytes());v.extend(2u64.to_be_bytes());
        v.extend([0,0,0]);
        let c=decode(&v,true).unwrap();
        assert_eq!(c.count,1);
        assert_eq!(c.data[21],1);
        assert_eq!(c.palette,["minecraft:oak_log[axis=x]"]);
    }
    #[test]
    fn refuses_excessive_nesting_and_inflated_input() {
        let mut v=Vec::new();
        for _ in 0..25 {tag(&mut v,10,"");}
        assert_eq!(decode(&v,false),Err(LARGE));
        let mut gz=GzEncoder::new(Vec::new(),Compression::fast());
        for _ in 0..=DECODED/65536 {gz.write_all(&[0;65536]).unwrap();}
        assert_eq!(decode(&gz.finish().unwrap(),true),Err(LARGE));
    }

    #[test]
    fn large_schematic_and_multibyte_palette_roundtrip() {
        let palette=(0..300).map(|i|format!("mod:variant_{i}")).collect();
        let cells=(0..120000).map(|i|1+(i%300) as u16).collect();
        let c=Blueprint::new([150,20,40],palette,cells).unwrap();
        let bytes=encode(&c,4000).unwrap();
        assert_eq!(decode(&bytes,false).unwrap(),c);
        assert_eq!(Blueprint::unpack(&c.pack()).unwrap(),c);
    }
    #[test]
    fn armor_stand_keeps_pose_position_and_rotation_without_uuid() {
        let a=Actor{kind:"minecraft:armor_stand".into(),pos:[0.5,0.,1.25],rot:[20.,0.],flags:3,pose:Some([[1.,2.,3.];6])};
        let c=Blueprint::build([3,1,2],vec![],vec![0;6],vec![a],0).unwrap();
        let p=crate::scene::Pose::new([0;3],1,true).unwrap();
        let d=c.oriented(p,vec![]).unwrap();
        assert_eq!(d.actors[0].pos,[0.75,0.,2.5]);
        assert_eq!(d.actors[0].rot,[70.,0.]);
        assert_eq!(d.actors[0].pose.unwrap()[0],[1.,-2.,-3.]);
        assert_eq!(decode(&encode(&d,4000).unwrap(),false).unwrap(),d);
        assert_eq!(Blueprint::unpack(&d.pack()).unwrap(),d);
        assert!(c.oriented(p.rotated(0,1),vec![]).is_err());
        assert!(!Actor::supported("minecraft:player"));
        assert!(!Actor::supported("minecraft:command_block_minecart"));
    }
    #[test]
    fn signed_litematic_actors_skip_unhandled_types() {
        let mut v=Vec::new();
        for k in ["","Regions","Home","Size"] {tag(&mut v,10,k);}
        int(&mut v,"x",-3);int(&mut v,"y",1);int(&mut v,"z",1);v.push(0);
        tag(&mut v,9,"BlockStatePalette");v.extend([10,0,0,0,1]);
        tag(&mut v,8,"Name");string(&mut v,"minecraft:stone");v.push(0);
        tag(&mut v,12,"BlockStates");v.extend([0,0,0,1]);v.extend(0u64.to_be_bytes());
        tag(&mut v,9,"Entities");v.extend([10,0,0,0,2]);
        for id in ["minecraft:pig","minecraft:player"]{
            tag(&mut v,8,"id");string(&mut v,id);
            tag(&mut v,9,"Pos");v.extend([6,0,0,0,3]);
            for x in [-1.5_f64,0.,0.5]{v.extend(x.to_be_bytes());}
            v.push(0);
        }
        v.extend([0,0,0]);
        let c=decode(&v,true).unwrap();
        assert_eq!(c.actors[0].pos,[0.5,0.,0.5]);
        assert_eq!((c.count,c.actors.len(),c.omitted),(3,1,1));
    }
}
