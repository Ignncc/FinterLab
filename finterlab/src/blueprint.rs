//! X-fast, then Z, then Y. Zero is air. The wire carries portable names,
//! never runtime IDs, paths, executable commands or opaque entity NBT.
use crate::scene::{Pos,Pose};
use std::collections::HashMap;

pub const NAME:usize=512;
pub const MAX_PLAN:usize=64*1024*1024;
// A short wire record can expand into a much larger Actor or Cargo value.
// Use the importer's existing NBT node ceiling for these collections too.
pub const MAX_RECORDS:usize=262_144;
pub const LIMIT:&str="Dimensiones no válidas o memoria insuficiente para el plano.";
pub type Error=&'static str;
pub type Cell=u16;
pub const DYES:[&str;16]=["white","orange","magenta","light_blue","yellow","lime","pink","gray",
    "light_gray","cyan","purple","blue","brown","green","red","black"];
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

// Typed portable metadata for newer imported decorations. The wire only
// carries this extra section for the new kinds, retaining old checkpoints.
#[derive(Debug,Clone,PartialEq)]
pub enum Decoration {
    Painting {anchor:Pos,facing:u8,variant:String},
    Frame {anchor:Pos,facing:u8,rotation:u8,item:Option<String>},
    Minecart {name:Option<String>,items:Vec<Stack>},
}
pub fn literal(v:&str)->bool {
    v.len()<=256 && !v.chars().any(char::is_control) && !v.trim_start().starts_with(['{','[','"'])
}
#[derive(Debug,Clone,PartialEq)]
pub struct Actor {
    pub kind:String,
    pub pos:[f64;3],
    pub rot:[f32;2],
    pub flags:u8,
    pub dye:Option<u8>,
    pub pose:Option<[[f32;3];6]>,
    pub detail:Option<Decoration>,
}
impl Actor {
    // Only spawn portable types with known behavior. Ignore game UUIDs,
    // passengers, equipment, inventories and command-bearing fields.
    pub fn supported(kind:&str)->bool {
        matches!(kind.strip_prefix("minecraft:").unwrap_or(""),
            "armor_stand"|"minecart"|"hopper_minecart"|"chest_minecart"|"painting"|"item_frame"|"glow_item_frame"|"cushion"|"villager"|"wandering_trader"|"iron_golem"|"snow_golem"|
            "cow"|"pig"|"chicken"|"sheep"|"cat"|"wolf"|"rabbit"|"horse"|"donkey"|"mule"|
            "llama"|"camel"|"parrot"|"bee"|"fox"|"goat"|"mooshroom"|"panda"|"polar_bear"|
            "allay"|"bat"|"ocelot"|"sniffer"|"armadillo"|"frog"|"turtle"|"axolotl"|
            "cod"|"salmon"|"pufferfish"|"tropical_fish"|"dolphin"|"squid"|"glow_squid"|
            "zombie"|"skeleton"|"spider"|"zombie_villager"|"husk"|"stray"|"drowned"|
            "witch"|"pillager"|"piglin"|"zombified_piglin"|"wither_skeleton"|"slime")
    }
    pub fn needs_detail(kind:&str)->bool {
        matches!(kind,"minecraft:painting"|"minecraft:item_frame"|"minecraft:glow_item_frame"|"minecraft:hopper_minecart"|"minecraft:chest_minecart")
    }
    pub fn anchor(&self)->Option<Pos> {
        match &self.detail {Some(Decoration::Painting{anchor,..}|Decoration::Frame{anchor,..})=>Some(*anchor),_=>None}
    }
    pub fn shift(&mut self,delta:Pos) {
        for i in 0..3 {self.pos[i]+=f64::from(delta[i]);}
        if let Some(Decoration::Painting{anchor,..}|Decoration::Frame{anchor,..})=&mut self.detail {
            for i in 0..3 {anchor[i]+=delta[i];}
        }
    }
    pub fn valid(&self,span:Pos)->bool {
        let detail=match (&self.detail,self.kind.as_str()) {
            (Some(Decoration::Painting{facing,variant,..}),"minecraft:painting")=>*facing<4 && resource(variant),
            (Some(Decoration::Frame{facing,rotation,item,..}),"minecraft:item_frame"|"minecraft:glow_item_frame")=>
                *facing<6 && *rotation<8 && item.as_ref().is_none_or(|i|resource(i) && i!="minecraft:air"),
            (Some(Decoration::Minecart{name,items}),"minecraft:hopper_minecart"|"minecraft:chest_minecart")=>
                name.as_ref().is_none_or(|n|!n.is_empty() && literal(n)) && valid_items(items,cart_slots(&self.kind)),
            (None,k)=>!Self::needs_detail(k),
            _=>false,
        };
        detail && self.anchor().is_none_or(|p|(0..3).all(|i|(0..span[i]).contains(&p[i]) && (f64::from(p[i])-self.pos[i]).abs()<=8.)) &&
        Self::supported(&self.kind) &&
        (self.kind=="minecraft:cushion")==self.dye.is_some() &&
        self.dye.is_none_or(|d|usize::from(d)<DYES.len()) && self.rot.iter().all(|r|r.is_finite()) &&
        (0..3).all(|i|(0.0..=span[i] as f64).contains(&self.pos[i])) &&
        self.pose.as_ref().is_none_or(|p|self.kind=="minecraft:armor_stand" && p.iter().flatten().all(|v|v.is_finite()))
    }
    pub fn check_pose(p:Pose)->Result<(),Error> {
        if p.turn>=4 {return Err("Con entidades, gira solo en Y o usa el espejo.");}
        Ok(())
    }
    pub fn transform(&self,p:Pose)->Result<Self,Error> {
        Self::check_pose(p)?;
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
        // Painting uses 2D south/west/north/east indices. Frames use the
        // six-direction down/up/north/south/west/east order.
        let horizontal=|f:u8| ((if p.mirrored {(4-f)%4}else{f})+p.turn)%4;
        match &mut a.detail {
            Some(Decoration::Painting{anchor,facing,..})=>{
                *anchor=p.remap(*anchor);
                *facing=horizontal(*facing);
            }
            Some(Decoration::Frame{anchor,facing,rotation,..})=>{
                *anchor=p.remap(*anchor);
                if *facing<2 {
                    let spin=if *facing==1 {2*p.turn}else{(8-2*p.turn)%8};
                    *rotation=((if p.mirrored {(8-*rotation)%8}else{*rotation})+spin)%8;
                }else{
                    let direction=[0,0,2,0,1,3][*facing as usize];
                    *facing=[3,4,2,5][horizontal(direction) as usize];
                    if p.mirrored {*rotation=(8-*rotation)%8;}
                }
            }
            _=>{}
        }
        a.rot[0]=(a.rot[0]+90.*p.turn as f32).rem_euclid(360.);
        Ok(a)
    }
}

// A portable, bounded inventory, never an arbitrary compound from a file.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Stack {pub slot:u8,pub id:String,pub count:u8}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Cargo {
    NamedChest{name:String,contents:Option<Box<Cargo>>},
    Items(Vec<Stack>),Loot(String,i64),
    Comparator(u8),
    Crafter{disabled:u16,items:Vec<Stack>},
    Sign{front:SignSide,back:SignSide,waxed:bool},
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct SignSide {pub lines:[String;4],pub dye:u8,pub glow:bool}
impl Default for SignSide {
    fn default()->Self{Self{lines:Default::default(),dye:15,glow:false}}
}
impl SignSide {
    pub fn valid(&self)->bool{
        usize::from(self.dye)<DYES.len() && self.lines.iter().all(|s|
            s.len()<=256 && !s.chars().any(char::is_control) &&
            !s.trim_start().starts_with(['{','[','"']))
    }
}
fn valid_items(v:&[Stack],n:u8)->bool{
    v.len()<=usize::from(n) && v.iter().all(|s|s.valid(n)) &&
        v.windows(2).all(|w|w[0].slot<w[1].slot)
}
pub type CargoMap=std::collections::BTreeMap<usize,Cargo>;

pub fn cart_slots(kind:&str)->u8 {
    match kind {"minecraft:chest_minecart"=>27,"minecraft:hopper_minecart"=>5,_=>0}
}

pub fn slots(state:&str)->u8 {
    match state.split('[').next().unwrap_or("").strip_prefix("minecraft:").unwrap_or("") {
        "chest"|"trapped_chest"|"barrel"|"shulker_box"=>27,
        n if n.ends_with("_shulker_box")=>27,
        "furnace"|"blast_furnace"|"smoker"=>3,
        "hopper"=>5,
        "dropper"|"dispenser"|"crafter"=>9,
        "brewing_stand"=>5,
        n if n.ends_with("_shelf")=>3,
        _=>0,
    }
}
fn resource(id:&str)->bool {
    id.len()<=255 && id.strip_prefix("minecraft:").is_some_and(|s|
        !s.is_empty() && s.split('/').all(|p| !matches!(p,""|"."|"..")) &&
        s.bytes().all(|c|c.is_ascii_lowercase() || c.is_ascii_digit() || b"/_.-".contains(&c)))
}
impl Stack {
    pub fn valid(&self,capacity:u8)->bool {
        self.slot<capacity && (1..=99).contains(&self.count) && resource(&self.id) && self.id!="minecraft:air"
    }
}
impl Cargo {
    pub fn valid(&self,state:&str)->bool {
        let n=slots(state);
        let block=state.split('[').next().unwrap_or("");
        match self {
            Self::NamedChest{name,contents}=>matches!(block,"minecraft:chest"|"minecraft:trapped_chest") &&
                !name.is_empty() && literal(name) && contents.as_deref().is_none_or(|c|
                    matches!(c,Self::Items(_)|Self::Loot(..)) && c.valid(state)),
            Self::Loot(path,_)=>matches!(n,9|27) && !state.starts_with("minecraft:crafter")
                && path.starts_with("minecraft:chests/") && resource(path),
            Self::Items(v)=>!v.is_empty() && valid_items(v,n),
            Self::Comparator(v)=>block=="minecraft:comparator" && *v<=15,
            Self::Crafter{disabled,items}=>block=="minecraft:crafter" && *disabled<=511 &&
                valid_items(items,9) && items.iter().all(|s|disabled&(1u16<<s.slot)==0),
            Self::Sign{front,back,..}=>block.starts_with("minecraft:") && block.ends_with("_sign") &&
                front.valid() && back.valid(),
        }
    }
    pub fn units(&self)->usize {match self {
        Self::NamedChest{contents,..}=>1+contents.as_deref().map_or(0,Self::units),
        Self::Items(v)=>v.len(),Self::Crafter{items,..}=>items.len()+1,_=>1}}
}

// Count variable-length fields with the same encoder used to write them.
// The dense grid needs only a multiplication in the sizing pass.
trait Wire {
    fn extend(&mut self,bytes:impl AsRef<[u8]>);
    fn push(&mut self,byte:u8){self.extend([byte]);}
}
struct Size(usize);
impl Wire for Size {
    fn extend(&mut self,bytes:impl AsRef<[u8]>){self.0=self.0.saturating_add(bytes.as_ref().len());}
}
struct Output<'a>(&'a mut Vec<u8>);
impl Wire for Output<'_> {
    fn extend(&mut self,bytes:impl AsRef<[u8]>){self.0.extend_from_slice(bytes.as_ref());}
}
fn put_text(buf:&mut impl Wire,v:&str) {
    buf.extend((v.len() as u16).to_le_bytes());buf.extend(v.as_bytes());
}
fn pack_stacks(buf:&mut impl Wire,stacks:&[Stack]){
    buf.push(stacks.len() as u8);
    for s in stacks {buf.extend([s.slot,s.count,s.id.len() as u8]);buf.extend(s.id.as_bytes());}
}
fn unpack_stacks(bytes:&mut &[u8],count:u8)->Result<Vec<Stack>,Error>{
    const BAD:&str="Copia incompleta o no válida.";
    if count>27{return Err(BAD);}
    let mut list=Vec::new();
    for _ in 0..count {
        let (header,rest)=bytes.split_at_checked(3).ok_or(BAD)?;
        let (id,rest)=rest.split_at_checked(usize::from(header[2])).ok_or(BAD)?;
        *bytes=rest;
        list.push(Stack{slot:header[0],count:header[1],id:std::str::from_utf8(id).map_err(|_|BAD)?.to_owned()});
    }
    Ok(list)
}

// Categories are advisory and local to a file import. Saved guides from
// previous versions carry only the total, so always retain a remainder.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct ImportNotes {
    pub slots:usize,
    pub pots:usize,
    pub shelves:usize,
    pub ticks:usize,
}
impl ImportNotes {
    pub fn merge(&mut self,other:Self) {
        self.slots+=other.slots;
        self.pots+=other.pots;
        self.shelves+=other.shelves;
        self.ticks+=other.ticks;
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
    pub cargo:CargoMap,
    pub ignored:usize,
    pub notes:ImportNotes,
    pub skipped_blocks:usize,
    pub skipped_regions:usize,
    pub adjusted_states:usize,
    pub first_unknown:Option<String>,
    // Client-only visual diagnostics. Zero cells stay zero in placement, wire and materials.
    pub unresolved:std::collections::BTreeMap<usize,std::sync::Arc<str>>,
}

fn take<'a>(b:&mut &'a [u8],n:usize)->Result<&'a [u8],Error> {
    let (front,rest)=b.split_at_checked(n).ok_or("Copia incompleta o no válida.")?;
    *b=rest;Ok(front)
}

impl Blueprint {
    pub fn new(span:Pos,palette:Vec<String>,data:Vec<Cell>)->Result<Self,Error> {
        Self::build(span,palette,data,Vec::new(),0)
    }
    pub fn build(span:Pos,palette:Vec<String>,data:Vec<Cell>,actors:Vec<Actor>,omitted:usize)->Result<Self,Error> {
        Self::build_inner(span,palette,data,actors,omitted,false)
    }
    pub(crate) fn build_inner(span:Pos,palette:Vec<String>,data:Vec<Cell>,actors:Vec<Actor>,omitted:usize,allow_empty:bool)->Result<Self,Error> {
        if volume(span)?!=data.len() || palette.len()>Cell::MAX as usize {return Err(LIMIT);}
        let mut used=vec![false;palette.len()+1];
        let mut count=0;
        for &i in &data {
            if usize::from(i)>palette.len(){return Err("Índice de material incorrecto.");}
            if i>0 {count+=1;used[usize::from(i)]=true;}
        }
        if !allow_empty && count==0 && actors.is_empty() {return Err("La selección no contiene bloques ni entidades compatibles.");}
        if actors.iter().any(|a|!a.valid(span)) {return Err("Entidad o posición no válida.");}
        for (k,name) in palette.iter().enumerate() {
            if !used[k+1] || air(name) || name.is_empty() || name.len()>NAME
                || !name.bytes().all(|b|b.is_ascii_alphanumeric() || b":/_.-[]=,".contains(&b)) {
                return Err("Estado de bloque no válido.");
            }
        }
        Ok(Self{span,palette,data,count,actors,omitted,cargo:CargoMap::new(),ignored:0,notes:ImportNotes::default(),
            skipped_blocks:0,skipped_regions:0,adjusted_states:0,first_unknown:None,unresolved:Default::default()})
    }

    // Map external palette IDs only on first use. This also deduplicates
    // equivalent states after resolving default properties in the registry.
    pub fn indexed<'a>(span:Pos,names:impl Iterator<Item=Result<&'a str,Error>>,
                       actors:Vec<Actor>,omitted:usize)->Result<Self,Error> {
        Self::indexed_region(span,names,actors,omitted,false)
    }
    // A region may intentionally contain only air. Only the combined plan
    // is required to contain at least one block or supported entity.
    pub(crate) fn indexed_region<'a>(span:Pos,names:impl Iterator<Item=Result<&'a str,Error>>,
                       actors:Vec<Actor>,omitted:usize,allow_empty:bool)->Result<Self,Error> {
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
        Self::build_inner(span,palette,data,actors,omitted,allow_empty)
    }
    pub fn cells(&self,pose:Pose)->impl Iterator<Item=(Pos,usize)>+'_ {
        let p=pose.with_span(self.span);
        self.data.iter().enumerate().filter_map(move |(i,&id)| {
            (id!=0).then(||(p.remap(local(self.span,i)),usize::from(id)-1))
        })
    }
    // Import only: a missing registry entry is a hole, never a substitute block.
    // Resolve each used state once, then compact the original grid in place.
    pub fn resolve_import(&mut self,mut resolve:impl FnMut(&str)->Option<(String,bool)>)->Result<(),Error> {
        let mut palette=Vec::new();
        let mut ids=HashMap::new();
        let mut map=vec![0];
        for name in &self.palette {
            let Some((state,adjusted))=resolve(name).filter(|(s,_)|!air(s) && s.len()<=NAME) else {
                self.first_unknown.get_or_insert_with(||name.chars().take(48).collect());
                map.push(0);
                continue;
            };
            self.adjusted_states+=usize::from(adjusted);
            let id=*ids.entry(state.clone()).or_insert_with(||{
                palette.push(state);
                palette.len() as Cell
            });
            map.push(id);
        }
        let mut labels=HashMap::<usize,std::sync::Arc<str>>::new();
        for (i,cell) in self.data.iter_mut().enumerate() {
            if *cell==0 {continue;}
            let original=usize::from(*cell);
            *cell=map[original];
            if *cell==0 {
                if self.unresolved.len()<MAX_RECORDS {
                    let label=labels.entry(original).or_insert_with(||self.palette[original-1].as_str().into());
                    self.unresolved.insert(i,label.clone());
                }
                self.skipped_blocks+=1;
                self.count-=1;
                if let Some(c)=self.cargo.remove(&i){self.ignored+=c.units();}
            }
        }
        self.palette=palette;
        Ok(())
    }
    pub fn oriented(&self,p:Pose,states:Vec<String>)->Result<Self,Error> {
        let mut local_pose=p.with_span(self.span);
        local_pose.min=[0;3];
        let size=local_pose.output_size();
        let actors=self.actors.iter().map(|a|a.transform(local_pose)).collect::<Result<_,_>>()?;
        let mut data=vec![0;self.data.len()];
        for (pos,m) in self.cells(local_pose) {data[index(size,pos)]=(m+1) as Cell;}
        let mut out=Self::build_inner(size,states,data,actors,self.omitted,!self.unresolved.is_empty())?;
        for (&i,name) in &self.unresolved {
            let p=local_pose.remap(local(self.span,i));
            out.unresolved.insert(index(size,p),name.clone());
        }
        out.ignored=self.ignored;
        out.notes=self.notes;
        out.skipped_blocks=self.skipped_blocks;
        out.skipped_regions=self.skipped_regions;
        out.adjusted_states=self.adjusted_states;
        out.first_unknown=self.first_unknown.clone();
        for (&i,cargo) in &self.cargo {
            let pos=local_pose.remap(local(self.span,i));
            out.cargo.insert(index(size,pos),self.facing_cargo(i,cargo,p.mirrored));
        }
        Ok(out)
    }
    fn facing_cargo(&self,i:usize,cargo:&Cargo,mirror:bool)->Cargo {
        let mut out=cargo.clone();
        let shelf=mirror && self.data.get(i).and_then(|id|id.checked_sub(1)).and_then(|id|self.palette.get(usize::from(id)))
            .is_some_and(|name|name.split('[').next().unwrap_or("").ends_with("_shelf"));
        if shelf {
            if let Cargo::Items(v)=&mut out {
                for item in v.iter_mut(){item.slot=2-item.slot;}
                v.reverse();
            }
        }
        out
    }
    pub fn contents(&self,pose:Pose)->std::collections::BTreeMap<Pos,Cargo>{
        let p=pose.with_span(self.span);
        self.cargo.iter().map(|(&i,c)|(p.remap(local(self.span,i)),self.facing_cargo(i,c,p.mirrored))).collect()
    }
    pub fn cargo_notice(&self,lang:crate::lang::Language)->String {
        self.cargo_lines(lang).join(" · ")
    }
    pub fn cargo_lines(&self,lang:crate::lang::Language)->Vec<String> {
        let mut parts=Vec::new();
        let ImportNotes{slots,pots,shelves,ticks}=self.notes;
        let rest=self.ignored.saturating_sub(slots+pots+shelves+ticks);
        for (n,label) in [
            (self.skipped_regions,lang.text("regiones omitidas","regions skipped")),
            (self.skipped_blocks,lang.text("bloques omitidos","blocks skipped")),
            (slots,if slots==1 {lang.text("ranura sin copiar","item slot skipped")}else{lang.text("ranuras sin copiar","item slots skipped")}),
            (pots,if pots==1 {lang.text("vasija sin su diseño","pot design skipped")}else{lang.text("vasijas sin su diseño","pot designs skipped")}),
            (shelves,lang.text(if shelves==1 {"librería sin sus libros"}else{"librerías sin sus libros"},
                               if shelves==1 {"bookshelf without books"}else{"bookshelves without books"})),
            (ticks,lang.text("actualizaciones sin copiar","scheduled updates skipped")),
            (rest,lang.text("datos sin copiar","data entries skipped")),
            (self.adjusted_states,lang.text("estados adaptados","states adjusted")),
        ] {
            if n>0 {parts.push(format!("{n} {label}"));}
        }
        if let Some(name)=&self.first_unknown {parts.push(format!("{} {name}",lang.text("Ej.:","Example:")));}
        if !self.cargo.is_empty(){parts.push(format!("{} {}",self.cargo.len(),lang.text("bloques con datos","blocks with data")));}
        parts
    }
    pub fn same_blocks(&self,other:&Self)->bool {
        self.cargo==other.cargo && self.span==other.span && self.actors==other.actors && self.data.len()==other.data.len() &&
            self.data.iter().zip(&other.data).all(|(&a,&b)|
                a.checked_sub(1).map(|i|&self.palette[i as usize])==b.checked_sub(1).map(|i|&other.palette[i as usize]))
    }
    #[cfg(test)]
    pub fn pack(&self)->Vec<u8> {self.pack_limited(MAX_PLAN).unwrap()}
    pub fn pack_limited(&self,limit:usize)->Result<Vec<u8>,Error> {
        if self.actors.len()>MAX_RECORDS || self.cargo.len()>MAX_RECORDS {return Err(LIMIT);}
        let mut size=Size(self.data.len().saturating_mul(size_of::<Cell>()));
        self.write_header(&mut size);
        if size.0>limit {return Err("El plano supera el límite de transferencia o guardado.");}
        let mut buf=Vec::new();
        buf.try_reserve_exact(size.0).map_err(|_|LIMIT)?;
        self.write_header(&mut Output(&mut buf));
        for &c in &self.data {buf.extend(c.to_le_bytes());}
        debug_assert_eq!(buf.len(),size.0);
        Ok(buf)
    }
    fn write_header(&self,buf:&mut impl Wire) {
        for x in self.span {buf.extend(x.to_le_bytes());}
        buf.extend((self.palette.len() as u16).to_le_bytes());
        for name in &self.palette {put_text(buf,name);}
        Self::write_actors(buf,&self.actors);
        self.pack_contents(buf);
    }
    pub fn pack_actors(buf:&mut Vec<u8>,actors:&[Actor]) {
        Self::write_actors(&mut Output(buf),actors);
    }
    fn write_actors(buf:&mut impl Wire,actors:&[Actor]) {
        buf.extend((actors.len() as u32).to_le_bytes());
        for a in actors {
            buf.push(a.kind.len() as u8);buf.extend(a.kind.as_bytes());
            for x in a.pos {buf.extend(x.to_le_bytes());}
            for x in a.rot {buf.extend(x.to_le_bytes());}
            if let Some(d)=a.dye {buf.push(d);}
            buf.push(a.flags);buf.push(a.pose.is_some() as u8);
            if let Some(parts)=a.pose {for f in parts.into_iter().flatten(){buf.extend(f.to_le_bytes());}}
            match &a.detail {
                Some(Decoration::Painting{anchor,facing,variant})=>{
                    for x in anchor {buf.extend(x.to_le_bytes());}buf.push(*facing);put_text(buf,variant);
                }
                Some(Decoration::Frame{anchor,facing,rotation,item})=>{
                    for x in anchor {buf.extend(x.to_le_bytes());}buf.extend([*facing,*rotation]);
                    put_text(buf,item.as_deref().unwrap_or(""));
                }
                Some(Decoration::Minecart{name,items})=>{
                    let name=name.as_deref().unwrap_or("");
                    // The high bit is unused by old names (at most 256 bytes).
                    let header=name.len() as u16 | if items.is_empty(){0}else{0x8000};
                    buf.extend(header.to_le_bytes());buf.extend(name.as_bytes());
                    if !items.is_empty(){pack_stacks(buf,items);}
                }
                None=>{}
            }
        }
    }
    fn pack_contents(&self,buf:&mut impl Wire) {
        buf.extend((self.cargo.len() as u32).to_le_bytes());
        for (&index,contents) in &self.cargo {
            buf.extend((index as u32).to_le_bytes());
            let contents=if let Cargo::NamedChest{name,contents}=contents {
                buf.push(252);buf.extend((name.len() as u16).to_le_bytes());buf.extend(name.as_bytes());
                let Some(inner)=contents.as_deref() else {buf.push(252);continue;};
                inner
            }else{contents};
            match contents {
                Cargo::NamedChest{..}=>buf.push(251), // invalid nested payload
                Cargo::Items(stacks)=>pack_stacks(buf,stacks),
                Cargo::Comparator(value)=>buf.extend([253,*value]),
                Cargo::Crafter{disabled,items}=>{
                    buf.push(254);buf.extend(disabled.to_le_bytes());pack_stacks(buf,items);
                }
                Cargo::Sign{front,back,waxed}=>{
                    buf.extend([255,u8::from(*waxed)]);
                    for side in [front,back] {
                        buf.extend([side.dye,u8::from(side.glow)]);
                        for line in &side.lines {
                            buf.extend((line.len() as u16).to_le_bytes());buf.extend(line.as_bytes());
                        }
                    }
                }
                Cargo::Loot(id,seed)=>{
                    buf.extend([0,id.len() as u8]);buf.extend(id.as_bytes());buf.extend(seed.to_le_bytes());
                }
            }
        }
    }
    pub fn unpack(mut bytes:&[u8])->Result<Self,Error> {
        const BAD:&str="Copia incompleta o no válida.";
        macro_rules! num {($t:ty)=>{<$t>::from_le_bytes(take(&mut bytes,size_of::<$t>())?.try_into().unwrap())}}
        let span=[num!(i32),num!(i32),num!(i32)];
        let len=volume(span)?.checked_mul(2).ok_or(BAD)?;
        let mut palette=Vec::new();
        for _ in 0..num!(u16) {
            let n=num!(u16) as usize;
            if n>NAME {return Err(BAD);}
            palette.push(std::str::from_utf8(take(&mut bytes,n)?).map_err(|_|BAD)?.to_owned());
        }
        let actors=Self::unpack_actors(&mut bytes,MAX_RECORDS)?;
        Self::unpack_contents(bytes,span,len,palette,actors)
    }
    pub fn unpack_actors(input:&mut &[u8],limit:usize)->Result<Vec<Actor>,Error>{
        const BAD:&str="Datos de entidades no válidos.";
        let mut bytes=*input;
        macro_rules! num {($t:ty)=>{<$t>::from_le_bytes(take(&mut bytes,size_of::<$t>())?.try_into().unwrap())}}
        let mut actors=Vec::new();
        let count=num!(u32) as usize;
        if count>limit || count>bytes.len()/35 {return Err(BAD);}
        for _ in 0..count {
            let n=num!(u8) as usize;
            let kind=std::str::from_utf8(take(&mut bytes,n)?).map_err(|_|BAD)?.to_owned();
            let pos=[num!(f64),num!(f64),num!(f64)];
            let rot=[num!(f32),num!(f32)];
            let dye=if kind=="minecraft:cushion"{Some(num!(u8))}else{None};
            let flags=num!(u8);
            let pose=match num!(u8) {
                0=>None,1=>{
                    let mut parts=[[0.;3];6];
                    for x in parts.iter_mut().flatten(){*x=num!(f32);}
                    Some(parts)
                }
                _=>return Err(BAD),
            };
            let get_text=|bytes:&mut &[u8]|->Result<String,Error>{
                let size=u16::from_le_bytes(take(bytes,2)?.try_into().unwrap()) as usize;
                if size>256{return Err(BAD);}
                Ok(std::str::from_utf8(take(bytes,size)?).map_err(|_|BAD)?.to_owned())
            };
            let detail=match kind.as_str(){
                "minecraft:painting"=>Some(Decoration::Painting{anchor:[num!(i32),num!(i32),num!(i32)],facing:num!(u8),variant:get_text(&mut bytes)?}),
                "minecraft:item_frame"|"minecraft:glow_item_frame"=>{
                    let anchor=[num!(i32),num!(i32),num!(i32)];let facing=num!(u8);let rotation=num!(u8);let item=get_text(&mut bytes)?;
                    Some(Decoration::Frame{anchor,facing,rotation,item:(!item.is_empty()).then_some(item)})
                }
                "minecraft:hopper_minecart"|"minecraft:chest_minecart"=>{
                    let header=num!(u16);
                    let len=usize::from(header&0x7fff);
                    if len>256{return Err(BAD);}
                    let name=std::str::from_utf8(take(&mut bytes,len)?).map_err(|_|BAD)?.to_owned();
                    let items=if header&0x8000!=0 {
                        let count=num!(u8);
                        unpack_stacks(&mut bytes,count)?
                    }else{vec![]};
                    Some(Decoration::Minecart{name:(!name.is_empty()).then_some(name),items})
                }
                _=>None,
            };
            actors.push(Actor{kind,pos,rot,flags,pose,dye,detail});
        }
        *input=bytes;
        Ok(actors)
    }
    fn unpack_contents(mut bytes:&[u8],span:Pos,len:usize,palette:Vec<String>,actors:Vec<Actor>)->Result<Self,Error> {
        const BAD:&str="Copia incompleta o no válida.";
        macro_rules! num {($t:ty)=>{<$t>::from_le_bytes(take(&mut bytes,size_of::<$t>())?.try_into().unwrap())}}
        let mut cargo=CargoMap::new();
        let n=num!(u32) as usize;
        if n>MAX_RECORDS || n>len/2 || n>bytes.len().saturating_sub(len)/6{return Err(BAD);}
        for _ in 0..n {
            let pos=num!(u32) as usize;
            let mut count=num!(u8);
            let mut name=if count==252 {
                let size=usize::from(num!(u16));
                if size>256{return Err(BAD);}
                let s=std::str::from_utf8(take(&mut bytes,size)?).map_err(|_|BAD)?.to_owned();
                count=num!(u8);Some(s)
            }else{None};
            let payload=if count==252 {
                Cargo::NamedChest{name:name.take().ok_or(BAD)?,contents:None}
            }else if count==253 {
                Cargo::Comparator(num!(u8))
            }else if count==254 {
                let disabled=num!(u16);
                let n=num!(u8);
                Cargo::Crafter{disabled,items:unpack_stacks(&mut bytes,n)?}
            }else if count==255 {
                let waxed=match num!(u8){0=>false,1=>true,_=>return Err(BAD)};
                let mut sides=Vec::new();
                for _ in 0..2 {
                    let dye=num!(u8);
                    let glow=match num!(u8){0=>false,1=>true,_=>return Err(BAD)};
                    let mut lines:[String;4]=Default::default();
                    for line in &mut lines {
                        let size=num!(u16) as usize;
                        if size>256{return Err(BAD);}
                        *line=std::str::from_utf8(take(&mut bytes,size)?).map_err(|_|BAD)?.to_owned();
                    }
                    sides.push(SignSide{dye,glow,lines});
                }
                let back=sides.pop().unwrap();let front=sides.pop().unwrap();
                Cargo::Sign{front,back,waxed}
            }else if count==0 {
                let size=num!(u8) as usize;
                let id=std::str::from_utf8(take(&mut bytes,size)?).map_err(|_|BAD)?.to_owned();
                Cargo::Loot(id,num!(i64))
            } else {
                Cargo::Items(unpack_stacks(&mut bytes,count)?)
            };
            let payload=if let Some(name)=name {Cargo::NamedChest{name,contents:Some(Box::new(payload))}}else{payload};
            if pos>=len/2 || cargo.insert(pos,payload).is_some(){return Err(BAD);}
        }
        if bytes.len()!=len {return Err(BAD);}
        let data=bytes.chunks_exact(2).map(|c|Cell::from_le_bytes([c[0],c[1]])).collect();
        let mut clip=Self::build(span,palette,data,actors,0)?;
        for (&pos,contents) in &cargo {
            let material=clip.data[pos].checked_sub(1).ok_or(BAD)?;
            if !contents.valid(&clip.palette[usize::from(material)]) {return Err(BAD);}
        }
        clip.cargo=cargo;
        Ok(clip)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unresolved_are_diagnostics_only_even_after_rotation() {
        let mut clip=sample();
        clip.resolve_import(|n|n.starts_with("minecraft:").then(||(n.into(),false))).unwrap();
        assert_eq!(clip.count,3);
        assert_eq!(clip.unresolved[&2].as_ref(),"finter:azul");
        assert_eq!(clip.data[2],0);
        let p=Pose::new([0;3],1,true).unwrap().with_span(clip.span);
        let transformed=clip.oriented(p,clip.palette.clone()).unwrap();
        let j=index(transformed.span,p.remap(local(clip.span,2)));
        assert_eq!(transformed.unresolved[&j].as_ref(),"finter:azul");
        assert_eq!(transformed.data[j],0);
        assert_eq!(transformed.cells(Pose::new([0;3],0,false).unwrap()).count(),3);
    }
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
        assert!(c.pack_limited(bytes.len()-1).is_err());
        assert_eq!(c.pack_limited(bytes.len()).unwrap(),bytes);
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
