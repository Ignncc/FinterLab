//! X-fast, then Z, then Y. Zero is air. The wire carries portable names,
//! never runtime IDs, paths, executable commands or opaque entity NBT.
use crate::scene::{Pos,Pose};
use std::collections::HashMap;

pub const NAME:usize=512;
pub const LIMIT:&str="Dimensiones no válidas o memoria insuficiente para el plano.";
pub type Error=&'static str;
pub type Cell=u16;
pub const FLAGS:[&str;8]=["Small","ShowArms","NoBasePlate","Marker","NoGravity","Invisible","NoAI","Silent"];
pub const PARTS:[&str;6]=["Head","Body","LeftArm","RightArm","LeftLeg","RightLeg"];

pub fn volume(span:Pos)->Result<usize,Error> {
    // The engine uses signed world coordinates. Check the product on wasm32 too.
    if span.iter().any(|&v|v<=0 || v>60_000_000) {return Err(LIMIT);}
    let n=span.into_iter().try_fold(1usize,|n,v|n.checked_mul(v as usize)).ok_or(LIMIT)?;
    if n>isize::MAX as usize / size_of::<Cell>() {return Err(LIMIT);}
    Ok(n)
}
pub fn corners(a:Pos,b:Pos)->Result<(Pos,Pos),Error> {
    let min=std::array::from_fn(|i|a[i].min(b[i]));
    let size=std::array::from_fn(|i|a[i].abs_diff(b[i]).saturating_add(1) as i32);
    volume(size)?;
    Ok((min,size))
}
pub fn local([w,_,d]:Pos,i:usize)->Pos {
    let (w,d)=(w as usize,d as usize);
    [(i%w) as i32,(i/w/d) as i32,(i/w%d) as i32]
}
pub fn index([w,_,d]:Pos,[x,y,z]:Pos)->usize {
    (y as usize*d as usize+z as usize)*w as usize+x as usize
}
pub fn air(name:&str)->bool {
    matches!(name,"minecraft:air"|"minecraft:void_air"|"minecraft:cave_air"|"air"|"void_air"|"cave_air")
}

#[derive(Debug,Clone,PartialEq)]
pub struct Actor {
    pub kind:String,
    pub pos:[f64;3],
    pub rot:[f32;2],
    pub flags:u8,
    pub pose:Option<[[f32;3];6]>,
}
impl Actor {
    // Only spawn portable living types with known behavior. Ignore game UUIDs,
    // passengers, equipment, inventories and command-bearing fields.
    pub fn supported(kind:&str)->bool {
        matches!(kind.strip_prefix("minecraft:").unwrap_or(""),
            "armor_stand"|"minecart"|"villager"|"wandering_trader"|"iron_golem"|"snow_golem"|
            "cow"|"pig"|"chicken"|"sheep"|"cat"|"wolf"|"rabbit"|"horse"|"donkey"|"mule"|
            "llama"|"camel"|"parrot"|"bee"|"fox"|"goat"|"mooshroom"|"panda"|"polar_bear"|
            "allay"|"bat"|"ocelot"|"sniffer"|"armadillo"|"frog"|"turtle"|"axolotl"|
            "cod"|"salmon"|"pufferfish"|"tropical_fish"|"dolphin"|"squid"|"glow_squid"|
            "zombie"|"skeleton"|"spider"|"zombie_villager"|"husk"|"stray"|"drowned"|
            "witch"|"pillager"|"piglin"|"zombified_piglin"|"wither_skeleton"|"slime")
    }
    pub fn valid(&self,span:Pos)->bool {
        Self::supported(&self.kind) && self.rot.iter().all(|r|r.is_finite()) &&
        (0..3).all(|i|(0.0..=span[i] as f64).contains(&self.pos[i])) &&
        self.pose.as_ref().is_none_or(|p|self.kind=="minecraft:armor_stand" && p.iter().flatten().all(|v|v.is_finite()))
    }
    pub fn transform(&self,p:Pose)->Result<Self,Error> {
        if p.turn>=4 {return Err("Con entidades, gira solo en Y o usa el espejo.");}
        let mut a=self.clone();
        let [mut x,y,z]=self.pos;
        let [w,_,d]=p.span.map(f64::from);
        if p.mirrored {
            x=w-x;
            a.rot[0]= -a.rot[0];
            if let Some(parts)=a.pose.as_mut() {
                parts.swap(2,3);parts.swap(4,5);
                for angles in parts {angles[1]= -angles[1];angles[2]= -angles[2];}
            }
        }
        let rel=match p.turn {0=>[x,y,z],1=>[d-z,y,x],2=>[w-x,y,d-z],_=>[z,y,w-x]};
        a.pos=std::array::from_fn(|i|rel[i]+p.min[i] as f64);
        a.rot[0]=(a.rot[0]+90.*p.turn as f32).rem_euclid(360.);
        Ok(a)
    }
}

#[derive(Debug,Clone,PartialEq)]
pub struct Blueprint {
    pub span:Pos,
    pub palette:Vec<String>,
    pub data:Vec<Cell>,
    pub count:usize,
    pub actors:Vec<Actor>,
    pub omitted:usize,
}

impl Blueprint {
    pub fn new(span:Pos,palette:Vec<String>,data:Vec<Cell>)->Result<Self,Error> {
        Self::build(span,palette,data,Vec::new(),0)
    }
    pub fn build(span:Pos,palette:Vec<String>,data:Vec<Cell>,actors:Vec<Actor>,omitted:usize)->Result<Self,Error> {
        if volume(span)?!=data.len() || palette.len()>Cell::MAX as usize {return Err(LIMIT);}
        let mut used=vec![false;palette.len()+1];
        let mut count=0;
        for &i in &data {
            if usize::from(i)>palette.len(){return Err("Índice de material incorrecto.");}
            if i>0 {count+=1;used[usize::from(i)]=true;}
        }
        if count==0 && actors.is_empty() {return Err("La selección no contiene bloques ni entidades compatibles.");}
        if actors.iter().any(|a|!a.valid(span)) {return Err("Entidad o posición no válida.");}
        for (k,name) in palette.iter().enumerate() {
            if !used[k+1] || air(name) || name.is_empty() || name.len()>NAME
                || !name.bytes().all(|b|b.is_ascii_alphanumeric() || b":/_.-[]=,".contains(&b)) {
                return Err("Estado de bloque no válido.");
            }
        }
        Ok(Self{span,palette,data,count,actors,omitted})
    }

    // Map external palette IDs only on first use. This also deduplicates
    // equivalent states after resolving default properties in the registry.
    pub fn indexed<'a>(span:Pos,names:impl Iterator<Item=Result<&'a str,Error>>,
                       actors:Vec<Actor>,omitted:usize)->Result<Self,Error> {
        let mut palette=Vec::new();
        let mut lookup=HashMap::new();
        let mut data=Vec::new();
        data.try_reserve_exact(volume(span)?).map_err(|_|LIMIT)?;
        for name in names {
            let name=name?;
            if air(name){data.push(0);continue;}
            let id=match lookup.entry(name) {
                std::collections::hash_map::Entry::Occupied(e)=>*e.get(),
                std::collections::hash_map::Entry::Vacant(e)=>{
                    palette.push(name.to_owned());
                    *e.insert(Cell::try_from(palette.len()).map_err(|_|"Demasiados estados distintos.")?)
                }
            };
            data.push(id);
        }
        Self::build(span,palette,data,actors,omitted)
    }
    pub fn cells(&self,pose:Pose)->impl Iterator<Item=(Pos,usize)>+'_ {
        let p=pose.with_span(self.span);
        self.data.iter().enumerate().filter_map(move |(i,&id)| {
            (id!=0).then(||(p.remap(local(self.span,i)),usize::from(id)-1))
        })
    }
    pub fn oriented(&self,p:Pose,states:Vec<String>)->Result<Self,Error> {
        let mut local_pose=p.with_span(self.span);
        local_pose.min=[0;3];
        let size=local_pose.output_size();
        let actors=self.actors.iter().map(|a|a.transform(local_pose)).collect::<Result<_,_>>()?;
        let mut data=vec![0;self.data.len()];
        for (pos,m) in self.cells(local_pose) {data[index(size,pos)]=(m+1) as Cell;}
        Self::build(size,states,data,actors,self.omitted)
    }
    pub fn same_blocks(&self,other:&Self)->bool {
        self.span==other.span && self.actors==other.actors && self.data.len()==other.data.len() &&
            self.data.iter().zip(&other.data).all(|(&a,&b)|
                a.checked_sub(1).map(|i|&self.palette[i as usize])==b.checked_sub(1).map(|i|&other.palette[i as usize]))
    }
    pub fn pack(&self)->Vec<u8> {
        let mut buf=Vec::new();
        for x in self.span {buf.extend(x.to_le_bytes());}
        buf.extend((self.palette.len() as u16).to_le_bytes());
        for name in &self.palette {
            buf.extend((name.len() as u16).to_le_bytes());buf.extend(name.as_bytes());
        }
        buf.extend((self.actors.len() as u32).to_le_bytes());
        for a in &self.actors {
            buf.push(a.kind.len() as u8);buf.extend(a.kind.as_bytes());
            for x in a.pos {buf.extend(x.to_le_bytes());}
            for x in a.rot {buf.extend(x.to_le_bytes());}
            buf.push(a.flags);buf.push(a.pose.is_some() as u8);
            if let Some(parts)=a.pose {for f in parts.into_iter().flatten(){buf.extend(f.to_le_bytes());}}
        }
        for &c in &self.data {buf.extend(c.to_le_bytes());}
        buf
    }
    pub fn unpack(mut bytes:&[u8])->Result<Self,Error> {
        const BAD:&str="Copia incompleta o no válida.";
        fn take<'a>(b:&mut &'a [u8],n:usize)->Result<&'a [u8],Error> {
            let (front,rest)=b.split_at_checked(n).ok_or(BAD)?;
            *b=rest;Ok(front)
        }
        macro_rules! num {($t:ty)=>{<$t>::from_le_bytes(take(&mut bytes,size_of::<$t>())?.try_into().unwrap())}}
        let span=[num!(i32),num!(i32),num!(i32)];
        let len=volume(span)?.checked_mul(2).ok_or(BAD)?;
        let mut palette=Vec::new();
        for _ in 0..num!(u16) {
            let n=num!(u16) as usize;
            if n>NAME {return Err(BAD);}
            palette.push(std::str::from_utf8(take(&mut bytes,n)?).map_err(|_|BAD)?.to_owned());
        }
        let mut actors=Vec::new();
        for _ in 0..num!(u32) {
            let n=num!(u8) as usize;
            let kind=std::str::from_utf8(take(&mut bytes,n)?).map_err(|_|BAD)?.to_owned();
            let pos=[num!(f64),num!(f64),num!(f64)];
            let rot=[num!(f32),num!(f32)];
            let flags=num!(u8);
            let pose=match num!(u8) {
                0=>None,1=>{
                    let mut parts=[[0.;3];6];
                    for x in parts.iter_mut().flatten(){*x=num!(f32);}
                    Some(parts)
                }
                _=>return Err(BAD),
            };
            actors.push(Actor{kind,pos,rot,flags,pose});
        }
        if bytes.len()!=len {return Err(BAD);}
        let data=bytes.chunks_exact(2).map(|c|Cell::from_le_bytes([c[0],c[1]])).collect();
        Self::build(span,palette,data,actors,0)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample()->Blueprint {
        Blueprint::new([2,1,3],vec!["minecraft:oak_log[axis=z]".into(),"finter:azul".into()],vec![1,0,2,1,0,1]).unwrap()
    }
    #[test]
    fn copied_corners_are_inclusive_and_order_independent() {
        let a=[29,-59,18];let b=[25,-60,20];
        assert_eq!(corners(a,b),Ok(([25,-60,18],[5,2,3])));
        assert_eq!(corners(b,a),corners(a,b));
        assert!(corners([i32::MIN;3],[i32::MAX;3]).is_err());
    }
    #[test]
    fn palette_and_negative_world_positions_round_trip() {
        let c=sample();
        let bytes=c.pack();
        assert_eq!(Blueprint::unpack(&bytes),Ok(c.clone()));
        for prefix in 0..bytes.len() {assert!(Blueprint::unpack(&bytes[..prefix]).is_err());}
        for turn in 0..24 {for flip in [false,true] {
            let p=Pose::new([25,-60,7],turn,flip).unwrap().with_span(c.span);
            let saved=c.oriented(p,c.palette.clone()).unwrap();
            let mut placed=c.cells(p).collect::<Vec<_>>();
            let mut reopened=saved.cells(Pose::new(p.min,0,false).unwrap()).collect::<Vec<_>>();
            placed.sort();reopened.sort();
            assert_eq!(placed,reopened);
            assert_eq!(reopened.len(),4);
        }}
    }
    #[test]
    fn limits_and_palette_references_are_checked_before_placement() {
        assert!(Blueprint::new([2,1,1],vec!["minecraft:air".into()],vec![1,1]).is_err());
        assert!(Blueprint::new([2,1,1],vec!["minecraft:dirt".into()],vec![1,2]).is_err());
        assert!(Blueprint::new([32,32,1],vec!["minecraft:dirt".into()],vec![1;1024]).is_ok());
        let mut cells=vec![0;2048];
        cells[..1025].fill(1);
        assert!(Blueprint::new([32,32,2],vec!["minecraft:dirt".into()],cells).is_ok());
        assert!(volume([0,1,1]).is_err());
        assert_eq!(volume([32,32,2]),Ok(2048));
        assert_eq!(volume([256,32,128]),Ok(1048576));
        assert_eq!(volume([16,4,16]),Ok(1024));
    }
}
