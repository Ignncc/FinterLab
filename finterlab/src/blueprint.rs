//! Paletted cuboid in x-fast, then z, then y order. Zero is always empty.
//! Numeric Horizon IDs, file paths and block entities never cross the channel.
use crate::scene::{Pos,Pose};

pub const VOLUME:usize=2048;
pub const SOLIDS:usize=1024;
pub const STATES:usize=48;
pub const NAME:usize=256;
pub const MAX_WIRE:usize=3+1+STATES*(NAME+2)+VOLUME;
pub const LIMIT:&str="Máximo 32 por eje, 2048 celdas, 1024 bloques y 48 estados.";
pub type Error=&'static str;

pub fn volume(span:Pos)->Result<usize,Error> {
    if span.iter().any(|x|!(1..=32).contains(x)) {return Err(LIMIT);}
    let n=span.into_iter().product::<i32>() as usize;
    if n>VOLUME {return Err(LIMIT);}
    Ok(n)
}

pub fn corners(a:Pos,b:Pos)->Result<(Pos,Pos),Error> {
    let min=std::array::from_fn(|i|a[i].min(b[i]));
    let size=std::array::from_fn(|i|a[i].abs_diff(b[i]).saturating_add(1) as i32);
    volume(size)?;
    Ok((min,size))
}

pub fn local(span:Pos,i:usize)->Pos {
    let [w,_,d]=span;
    let n=i as i32;
    [n%w,n/(w*d),(n/w)%d]
}

pub fn index([w,_,d]:Pos,[x,y,z]:Pos)->usize { ((y*d+z)*w+x) as usize }

pub fn air(name:&str)->bool {
    matches!(name,"minecraft:air"|"minecraft:void_air"|"minecraft:cave_air"|"air"|"void_air"|"cave_air")
}

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Blueprint {
    pub span:Pos,
    pub palette:Vec<String>,
    pub data:Vec<u8>,
    pub count:usize,
}

impl Blueprint {
    pub fn new(span:Pos, palette:Vec<String>,data:Vec<u8>)->Result<Self,Error> {
        if volume(span)?!=data.len() || palette.len()>STATES {return Err(LIMIT);}
        let mut used=[false;STATES+1];
        let mut count=0;
        for &i in &data {
            if usize::from(i)>palette.len(){return Err("Índice de material incorrecto.");}
            if i>0 {count+=1; used[usize::from(i)]=true;}
        }
        if count==0 {return Err("La selección está vacía.");}
        if count>SOLIDS {return Err(LIMIT);}
        for (k,name) in palette.iter().enumerate() {
            if !used[k+1] || air(name) || name.is_empty() || name.len()>NAME
                || !name.bytes().all(|b|b.is_ascii_alphanumeric() || b":/_.-[]=,".contains(&b)) {
                return Err("Estado de bloque no válido.");
            }
        }
        Ok(Self{span,palette,data,count})
    }

    pub fn from_names(span:Pos,names:Vec<String>)->Result<Self,Error> {
        if volume(span)?!=names.len(){return Err(LIMIT);}
        let mut palette=Vec::new();
        let mut data=Vec::with_capacity(names.len());
        for name in names {
            if air(&name) {data.push(0);continue;}
            let i=match palette.iter().position(|s|s==&name) {
                Some(i)=>i,
                None=>{
                    if palette.len()>=STATES {return Err(LIMIT);}
                    palette.push(name);palette.len()-1
                }
            };
            data.push((i+1) as u8);
        }
        Self::new(span,palette,data)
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
        let mut data=vec![0;self.data.len()];
        for (pos,m) in self.cells(local_pose) {data[index(size,pos)]=(m+1) as u8;}
        Self::new(size,states,data)
    }

    // Palette IDs can be renumbered in first-seen order when reading a rotated file.
    pub fn same_blocks(&self,other:&Self)->bool {
        self.span==other.span && self.data.len()==other.data.len() &&
            self.data.iter().zip(&other.data).all(|(&a,&b)|
                a.checked_sub(1).map(|i|&self.palette[i as usize])==b.checked_sub(1).map(|i|&other.palette[i as usize]))
    }

    pub fn pack(&self)->Vec<u8> {
        let mut buf=self.span.map(|x|x as u8).to_vec();
        buf.push(self.palette.len() as u8);
        for name in &self.palette {
            buf.extend_from_slice(&(name.len() as u16).to_be_bytes());
            buf.extend_from_slice(name.as_bytes());
        }
        buf.extend_from_slice(&self.data);
        buf
    }

    pub fn unpack(bytes:&[u8])->Result<Self,Error> {
        const BAD:&str="Copia incompleta o no válida.";
        if !(4..=MAX_WIRE).contains(&bytes.len()) || bytes[3] as usize>STATES {return Err(BAD);}
        let size=[bytes[0] as i32,bytes[1] as i32,bytes[2] as i32];
        let mut palette=Vec::new();
        let mut rest=&bytes[4..];
        for _ in 0..bytes[3] {
            if rest.len()<2 {return Err(BAD);}
            let n=u16::from_be_bytes([rest[0],rest[1]]) as usize;
            if n>NAME || rest.len()<n+2 {return Err(BAD);}
            palette.push(std::str::from_utf8(&rest[2..2+n]).map_err(|_|BAD)?.to_string());
            rest=&rest[2+n..];
        }
        Self::new(size,palette,rest.to_vec())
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
        assert!(Blueprint::new([32,32,2],vec!["minecraft:dirt".into()],cells).is_err());
        assert!(volume([0,1,1]).is_err());
        assert_eq!(volume([32,32,2]),Ok(2048));
        assert!(volume([32,32,3]).is_err());
        assert_eq!(volume([16,4,16]),Ok(1024));
    }
}
