//! Bounded Java edition NBT. Import only the portable subset of entity data.
use std::{collections::BTreeMap,io::{Read,Write}};
use flate2::{bufread::GzDecoder,write::GzEncoder,Compression};
use crate::blueprint::{Actor,Blueprint,Cargo,Stack,SignSide,DYES,slots,volume,NAME,PARTS,FLAGS};

pub const FILE_MAX:usize=16*1024*1024;
const DECODED:usize=64*1024*1024;
const BAD:&str="Archivo NBT incompleto o incompatible.";
const EXTRA:&str="Datos especiales de bloque incompatibles. Revisa el plano original.";
const TICKS:&str="Hay eventos pendientes. Espera a que se estabilice la zona y vuelve a copiar.";
const MISMATCH:&str="Los datos de bloque no coinciden con las posiciones del plano.";
const LARGE:&str="Archivo demasiado grande o complejo para FinterLab.";
type Result<T>=std::result::Result<T,&'static str>;
type Fields=BTreeMap<String,Tag>;

enum Tag {
    Num(i32), Long(i64), Ints(Vec<i32>), Real(f64), Text(String), Bytes(Vec<u8>), Longs(Vec<u64>),
    List(Vec<Tag>), Map(Fields),
}
impl Tag {
    fn map(&self)->Result<&Fields> {if let Self::Map(m)=self {Ok(m)} else {Err(BAD)}}
    fn num(&self)->Result<i32> {if let Self::Num(n)=self {Ok(*n)} else {Err(BAD)}}
    fn text(&self)->Result<&str> {if let Self::Text(t)=self {Ok(t)} else {Err(BAD)}}
}
fn get<'a>(m:&'a Fields,key:&str)->Result<&'a Tag> {m.get(key).ok_or(BAD)}
/// Only blocks whose empty block entity Horizon can create from the block
/// state alone. Never forward file NBT into the game or accept custom namespaces.
pub fn default_kind(state:&str)->Option<&'static str> {
    let id=state.split('[').next()?.strip_prefix("minecraft:")?;
    Some(match id {
        "chest"=>"minecraft:chest",
        "trapped_chest"=>"minecraft:trapped_chest",
        "barrel"=>"minecraft:barrel",
        "furnace"=>"minecraft:furnace",
        "blast_furnace"=>"minecraft:blast_furnace",
        "smoker"=>"minecraft:smoker",
        "lectern" if !state.contains("has_book=true")=>"minecraft:lectern",
        "dispenser"=>"minecraft:dispenser",
        "dropper"=>"minecraft:dropper",
        "hopper"=>"minecraft:hopper",
        "brewing_stand"=>"minecraft:brewing_stand",
        "water_cauldron"=>"minecraft:water_cauldron",
        "crafter"=>"minecraft:crafter",
        "comparator"=>"minecraft:comparator",
        "shulker_box"=>"minecraft:shulker_box",
        name if name.ends_with("_shulker_box")=>"minecraft:shulker_box",
        name if name.ends_with("_hanging_sign")=>"minecraft:hanging_sign",
        name if name.ends_with("_sign")=>"minecraft:sign",
        name if name.ends_with("_banner")=>"minecraft:banner",
        name if name.ends_with("_bed")=>"minecraft:bed",
        name if name.ends_with("_shelf")=>"minecraft:shelf",
        _=>return None,
    })
}

fn empty_field(key:&str,value:&Tag)->Result<()> {
    match (key,value) {
        ("speed_multiplier",Tag::Real(1.0))|("is_waxed",Tag::Num(0))=>Ok(()),
        ("front_text"|"back_text",Tag::Map(m)) if m.iter().all(|(k,v)|match (k.as_str(),v) {
            ("messages",Tag::List(lines))=>lines.iter().all(|line|line.text()==Ok("")),
            ("has_glowing_text",Tag::Num(0))=>true,
            ("color",Tag::Text(c))=>c=="black",
            _=>false,
        })=>Ok(()),
        ("components"|"RecipesUsed"|"recipes_used",Tag::Map(m)) if m.is_empty()=>Ok(()),
        ("lit_total_time"|"lit_time_remaining"|"cooking_time_spent"|"CookTime"|"BurnTime"|
         "align_items_to_bottom"|"Page"|"page",Tag::Num(0))=>Ok(()),
        ("cooking_total_time"|"CookTimeTotal",Tag::Num(0|200))=>Ok(()),
        ("TransferCooldown",Tag::Num(-1|0))=>Ok(()),
        ("Lock"|"CustomName",Tag::Text(s)) if s.is_empty()=>Ok(()),
        _=>Err(EXTRA),
    }
}

fn stack(t:&Tag,capacity:u8)->Option<Stack> {
    let m=t.map().ok()?;
    // Reject ambiguous fields and omit the entire stack if it carries
    // special components. A plain replacement would misrepresent that item.
    for (key,v) in m {
        match (key.as_str(),v) {
            ("id"|"Slot"|"slot"|"Count"|"count",_)=>{},
            ("components"|"tag",Tag::Map(empty)) if empty.is_empty()=>{},
            ("Damage",Tag::Num(0))=>{},
            _=>return None,
        }
    }
    if (m.contains_key("Slot") && m.contains_key("slot")) ||
       (m.contains_key("Count") && m.contains_key("count")) {return None;}
    let slot=m.get("Slot").or_else(||m.get("slot"))?.num().ok()?.try_into().ok()?;
    let count=m.get("Count").or_else(||m.get("count")).map(Tag::num).transpose().ok()?.unwrap_or(1).try_into().ok()?;
    let s=Stack{slot,id:m.get("id")?.text().ok()?.to_owned(),count};
    s.valid(capacity).then_some(s)
}

// Portable literal text only, without arbitrary component compounds, click
// events, selectors, or commands from schematic NBT.
fn sign_side(m:&Fields)->Option<SignSide>{
    if !m.keys().all(|k|matches!(k.as_str(),"messages"|"color"|"has_glowing_text")){return None;}
    let Tag::List(v)=m.get("messages")? else{return None};
    if v.len()!=4{return None;}
    let mut side=SignSide::default();
    for (line,t) in side.lines.iter_mut().zip(v){
        let text=t.text().ok()?;
        if text.trim_start().starts_with(['{','[','"']) {return None;}
        *line=text.to_owned();
    }
    if let Some(v)=m.get("color"){side.dye=DYES.iter().position(|&d|v.text()==Ok(d))? as u8;}
    if let Some(v)=m.get("has_glowing_text"){side.glow=match v.num().ok()?{0=>false,1=>true,_=>return None};}
    side.valid().then_some(side)
}

fn inventory(tile:&Fields,state:&str)->Result<(Option<Cargo>,usize)> {
    let mut items=BTreeMap::new();
    let mut ignored=0usize;
    let mut loot=None;
    let mut seed=None;
    let mut special=false;
    let block=state.split('[').next().unwrap_or("");
    let mut signal=None;
    let mut disabled=None;
    let mut sign=[None,None];
    let mut waxed=false;
    let nested=tile.get("Data").map(Tag::map).transpose()?;
    let fields=tile.iter().filter(|(k,_)|!matches!(k.as_str(),"id"|"Id"|"x"|"y"|"z"|"Pos"|"Data"));
    for (k,v) in fields.chain(nested.into_iter().flatten()) {
        match (k.as_str(),v) {
            ("Items"|"items",Tag::List(entries))=>{
                for t in entries {
                    let Some(s)=stack(t,slots(state)) else {ignored+=1;continue};
                    if let std::collections::btree_map::Entry::Vacant(e)=items.entry(s.slot){e.insert(s);}
                    else {ignored+=1;}
                }
            }
            ("LootTable"|"loot_table",Tag::Text(id)) if loot.is_none()=>loot=Some(id.clone()),
            ("LootTableSeed"|"loot_table_seed",Tag::Long(n)) if seed.is_none()=>seed=Some(*n),
            ("LootTableSeed"|"loot_table_seed",Tag::Num(n)) if seed.is_none()=>seed=Some(i64::from(*n)),
            ("OutputSignal",Tag::Num(n)) if block=="minecraft:comparator" && (0..=15).contains(n)=>signal=Some(*n as u8),
            ("disabled_slots",Tag::Ints(v)) if block=="minecraft:crafter" && v.iter().all(|n|(0..9).contains(n))=>{
                disabled=Some(v.iter().fold(0u16,|mask,&slot|mask|(1u16<<slot)));
            }
            ("crafting_ticks_remaining"|"triggered",Tag::Num(0)) if block=="minecraft:crafter"=>{},
            ("front_text"|"back_text",Tag::Map(m)) if block.ends_with("_sign")=>{
                match sign_side(m){
                    Some(side)=>sign[usize::from(k=="back_text")]=Some(side),
                    None=>special=true,
                }
            }
            ("is_waxed",Tag::Num(n @ (0|1))) if block.ends_with("_sign")=>waxed=*n==1,
            _ if empty_field(k,v).is_ok()=>{},
            _=>special=true,
        }
    }
    ignored+=usize::from(special);
    if let Some(id)=loot {
        let cargo=Cargo::Loot(id,seed.unwrap_or(0));
        if items.is_empty() && cargo.valid(state){return Ok((Some(cargo),ignored));}
        ignored+=1;
    } else if seed.is_some(){ignored+=1;}
    if let Some(value)=signal {return Ok((Some(Cargo::Comparator(value)),ignored));}
    if let Some(mut mask)=disabled {
        // Vanilla rejects a disabled slot containing an item. Preserve the item
        // and report a contradictory mask instead of silently deleting contents.
        for &slot in items.keys() {if mask&(1u16<<slot)!=0{mask&=!(1u16<<slot);ignored+=1;}}
        return Ok((Some(Cargo::Crafter{disabled:mask,items:items.into_values().collect()}),ignored));
    }
    if sign.iter().any(Option::is_some) || waxed {
        let [front,back]=sign.map(|s|s.unwrap_or_default());
        let blank=SignSide::default();
        if front!=blank || back!=blank || waxed {
            return Ok((Some(Cargo::Sign{front,back,waxed}),ignored));
        }
    }
    let cargo=(!items.is_empty()).then(||Cargo::Items(items.into_values().collect()));
    Ok((cargo,ignored))
}

// Litematica uses local x/y/z (relative to the minimum block, including
// negative extents). Sponge uses Pos and, in v3, a nested Data compound.
fn normalize_lecterns(clip:&mut Blueprint) {
    for state in &mut clip.palette {
        if state.starts_with("minecraft:lectern[") && state.contains("has_book=true") {
            *state=state.replace("has_book=true","has_book=false");
            clip.ignored+=1;
        }
    }
}

fn check_tiles(m:&Fields,clip:&mut Blueprint,seen:&mut std::collections::HashSet<usize>)->Result<()> {
    for key in ["PendingBlockTicks","PendingFluidTicks"] {
        if let Some(t)=m.get(key) {
            if !matches!(t,Tag::List(v) if v.is_empty()) {return Err(TICKS);}
        }
    }
    for key in ["TileEntities","BlockEntities"] {
        let Some(tag)=m.get(key) else {continue};
        let Tag::List(tiles)=tag else {return Err(BAD)};
        for t in tiles {
            let tile=t.map()?;
            let id=tile.get("id").or_else(||tile.get("Id")).ok_or(EXTRA)?.text()?;
            let pos=match tile.get("Pos") {
                Some(Tag::Ints(p))=>p.as_slice().try_into().map_err(|_|MISMATCH)?,
                None=>[get(tile,"x")?.num()?,get(tile,"y")?.num()?,get(tile,"z")?.num()?],
                _=>return Err(MISMATCH),
            };
            if (0..3).any(|i|!(0..clip.span[i]).contains(&pos[i])) {return Err(MISMATCH);}
            let index=crate::blueprint::index(clip.span,pos);
            if !seen.insert(index){return Err(MISMATCH);}
            let material=clip.data[index].checked_sub(1).ok_or(MISMATCH)?;
            let state=&clip.palette[usize::from(material)];
            if default_kind(state).ok_or(EXTRA)?!=id {return Err(MISMATCH);}
            if tile.get("Id").is_some_and(|alt|alt.text()!=Ok(id)){return Err(MISMATCH);}
            let (cargo,ignored)=inventory(tile,state)?;
            if let Some(c)=cargo{clip.cargo.insert(index,c);}
            clip.ignored+=ignored;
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
            4=>Tag::Long(i64::from_be_bytes(self.take(8)?.try_into().unwrap())),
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
            11=>{
                let n=self.len()?;
                let v=self.take(n.checked_mul(4).ok_or(BAD)?)?.chunks_exact(4)
                    .map(|b|i32::from_be_bytes(b.try_into().unwrap())).collect();
                Tag::Ints(v)
            }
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
        let dye=if id=="minecraft:cushion" {
            // Position is local to the plan. Never reuse world-space block_pos.
            let color=data.get("color").map(Tag::text).transpose()?.unwrap_or("white");
            let Some(index)=DYES.iter().position(|&s|s==color) else{continue};
            Some(index as u8)
        } else {None};
        actors.push(Actor{kind:id.to_owned(),pos,rot,flags,pose,dye});
    }
    let omitted=entries.len()-actors.len();
    Ok((actors,omitted))
}

fn sponge(m:&Fields)->Result<Blueprint> {
    let m=match m.get("Schematic"){Some(t)=>t.map()?,None=>m};
    let span=[get(m,"Width")?.num()?,get(m,"Height")?.num()?,get(m,"Length")?.num()?];
    let count=volume(span)?;
    let (blocks,key)=match get(m,"Version")?.num()? {
        2=>(m,"BlockData"),3=>(get(m,"Blocks")?.map()?,"Data"),
        _=>return Err("Usa un archivo Sponge .schem v2 o v3."),
    };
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
    let mut clip=Blueprint::indexed(span,states,actors,omitted)?;
    if bytes.next().is_some(){return Err(BAD);}
    normalize_lecterns(&mut clip);
    let mut seen=std::collections::HashSet::new();
    check_tiles(m,&mut clip,&mut seen)?;
    if key=="Data" {check_tiles(blocks,&mut clip,&mut seen)?;}
    Ok(clip)
}

fn litematic(m:&Fields)->Result<Blueprint> {
    let regions=get(m,"Regions")?.map()?;
    if regions.len()!=1 {return Err("Elige un .litematic con una sola región.");}
    let r=regions.values().next().ok_or(BAD)?.map()?;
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
    let mut clip=Blueprint::indexed(span,names,actors,omitted)?;
    normalize_lecterns(&mut clip);
    check_tiles(r,&mut clip,&mut std::collections::HashSet::new())?;
    Ok(clip)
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
fn encode_stacks(out:&mut Vec<u8>,items:&[Stack]){
    tag(out,9,"Items");out.push(10);out.extend((items.len() as i32).to_be_bytes());
    for s in items {
        tag(out,1,"Slot");out.push(s.slot);
        tag(out,8,"id");string(out,&s.id);
        int(out,"count",i32::from(s.count));out.push(0);
    }
}
fn encode_sign_side(out:&mut Vec<u8>,key:&str,s:&SignSide){
    tag(out,10,key);
    tag(out,9,"messages");out.extend([8,0,0,0,4]);for l in &s.lines{string(out,l);}
    tag(out,8,"color");string(out,DYES[usize::from(s.dye)]);
    tag(out,1,"has_glowing_text");out.push(u8::from(s.glow));out.push(0);
}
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
    // Only emit the typed subset, in the Sponge v3 nested Data compound.
    let kinds:Vec<_>=clip.palette.iter().map(|s|default_kind(s)).collect();
    if kinds.iter().any(Option::is_some) {
        tag(&mut out,9,"BlockEntities");out.push(10);
        let start=out.len();
        out.extend([0;4]);
        let mut n=0i32;
        for (i,&cell) in clip.data.iter().enumerate() {
            let Some(kind)=cell.checked_sub(1).and_then(|m|kinds[usize::from(m)]) else {continue};
            tag(&mut out,8,"Id");string(&mut out,kind);
            tag(&mut out,11,"Pos");out.extend(3i32.to_be_bytes());
            for x in crate::blueprint::local(clip.span,i) {out.extend(x.to_be_bytes());}
            tag(&mut out,10,"Data");
            match clip.cargo.get(&i) {
                Some(Cargo::Loot(id,seed))=>{
                    tag(&mut out,8,"LootTable");string(&mut out,id);
                    tag(&mut out,4,"LootTableSeed");out.extend(seed.to_be_bytes());
                }
                Some(Cargo::Items(items))=>encode_stacks(&mut out,items),
                Some(Cargo::Comparator(value))=>int(&mut out,"OutputSignal",i32::from(*value)),
                Some(Cargo::Crafter{disabled,items})=>{
                    encode_stacks(&mut out,items);
                    tag(&mut out,11,"disabled_slots");out.extend(disabled.count_ones().to_be_bytes());
                    for slot in 0i32..9 {if disabled&(1u16<<slot)!=0{out.extend(slot.to_be_bytes());}}
                }
                Some(Cargo::Sign{front,back,waxed})=>{
                    encode_sign_side(&mut out,"front_text",front);encode_sign_side(&mut out,"back_text",back);
                    tag(&mut out,1,"is_waxed");out.push(u8::from(*waxed));
                }
                None=>{},
            }
            out.extend([0,0]);
            if out.len()>DECODED {return Err(LARGE);}
            n+=1;
        }
        out[start..start+4].copy_from_slice(&n.to_be_bytes());
    }
    out.push(0);
    tag(&mut out,9,"Entities");out.push(10);out.extend((clip.actors.len() as i32).to_be_bytes());
    for a in &clip.actors {
        tag(&mut out,8,"Id");string(&mut out,&a.kind);
        tag(&mut out,9,"Pos");out.extend([6,0,0,0,3]);
        for x in a.pos {out.extend(x.to_be_bytes());}
        tag(&mut out,10,"Data");
        tag(&mut out,9,"Rotation");out.extend([5,0,0,0,2]);
        for x in a.rot {out.extend(x.to_be_bytes());}
        if let Some(dye)=a.dye {
            tag(&mut out,8,"color");string(&mut out,DYES[usize::from(dye)]);
            tag(&mut out,11,"block_pos");out.extend(3i32.to_be_bytes());
            for x in a.pos {out.extend((x.floor() as i32).to_be_bytes());}
        }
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
        let a=Actor{kind:"minecraft:armor_stand".into(),pos:[0.5,0.,1.25],rot:[20.,0.],flags:3,dye:None,pose:Some([[1.,2.,3.];6])};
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
    fn furnished_lite(item:bool,tick:bool)->Vec<u8>{
        let mut v=Vec::new();
        for k in ["","Regions","Room","Size"] {tag(&mut v,10,k);}
        int(&mut v,"x",6);int(&mut v,"y",1);int(&mut v,"z",1);v.push(0);
        let palette=["chest","barrel","red_bed","furnace","oak_shelf","lectern"];
        tag(&mut v,9,"BlockStatePalette");v.extend([10,0,0,0,6]);
        for name in palette {
            tag(&mut v,8,"Name");string(&mut v,&format!("minecraft:{name}"));v.push(0);
        }
        tag(&mut v,12,"BlockStates");v.extend([0,0,0,1]);
        v.extend((0u64..6).fold(0u64,|bits,i|bits|(i<<(3*i))).to_be_bytes());
        tag(&mut v,9,"TileEntities");v.extend([10,0,0,0,6]);
        for (i,id) in ["chest","barrel","bed","furnace","shelf","lectern"].iter().enumerate() {
            tag(&mut v,8,"id");string(&mut v,&format!("minecraft:{id}"));
            int(&mut v,"x",i as i32);int(&mut v,"y",0);int(&mut v,"z",0);
            tag(&mut v,10,"components");v.push(0);
            if i==0 && item {
                tag(&mut v,9,"Items");v.extend([10,0,0,0,1]);
                tag(&mut v,8,"id");string(&mut v,"minecraft:diamond");v.push(0);
            } else if i!=2 && i!=5 {tag(&mut v,9,"Items");v.extend([0;5]);}
            if i==3 {
                for key in ["lit_total_time","cooking_time_spent","lit_time_remaining","cooking_total_time"] {
                    int(&mut v,key,0);
                }
                tag(&mut v,10,"RecipesUsed");v.push(0);
            }
            if i==4 {tag(&mut v,1,"align_items_to_bottom");v.push(0);}
            v.push(0);
        }
        tag(&mut v,9,"PendingBlockTicks");v.extend([10,0,0,0,tick as u8]);
        if tick {v.push(0);}
        tag(&mut v,9,"PendingFluidTicks");v.extend([0;5]);
        v.extend([0,0,0]);
        v
    }

    #[test]
    fn empty_decorations_survive_litematic_wire_and_sponge_v3() {
        let c=decode(&furnished_lite(false,false),true).unwrap();
        assert_eq!(c.count,6);
        assert_eq!(c.palette.len(),6);
        assert_eq!(Blueprint::unpack(&c.pack()).unwrap(),c);
        for turn in 0..4 {for flip in [false,true] {
            let pose=crate::scene::Pose::new([0;3],turn,flip).unwrap();
            let rotated=c.oriented(pose,c.palette.clone()).unwrap();
            let bytes=encode(&rotated,4671).unwrap();
            assert!(rotated.same_blocks(&decode(&bytes,false).unwrap()));
        }}
        assert!(Actor::supported("minecraft:minecart"));
        assert!(!Actor::supported("minecraft:chest_minecart"));
        assert!(default_kind("other:chest").is_none());
        assert!(default_kind("minecraft:lectern[has_book=true]").is_none());
    }
    #[test]
    fn items_tick_events_and_mismatched_tiles_are_never_silently_dropped() {
        assert_eq!(decode(&furnished_lite(true,false),true).unwrap().ignored,1);
        assert_eq!(decode(&furnished_lite(false,true),true),Err(TICKS));
        let mut wrong=furnished_lite(false,false);
        let p=wrong.windows(15).rposition(|s|s==b"minecraft:chest").unwrap();
        wrong[p..p+15].copy_from_slice(b"minecraft:shelf");
        assert_eq!(decode(&wrong,true),Err(MISMATCH));
        let mut out=furnished_lite(false,false);
        let x=out.windows(4).rposition(|s|s==[3,0,1,b'x']).unwrap()+4;
        for invalid in [-1i32,6,0] {
            out[x..x+4].copy_from_slice(&invalid.to_be_bytes());
            assert_eq!(decode(&out,true),Err(MISMATCH));
        }
    }
    #[test]
    fn sponge_v2_ignores_unknown_loot_without_blocking() {
        let mut v=Vec::new();
        tag(&mut v,10,"Schematic");int(&mut v,"Version",2);
        for k in ["Width","Height","Length"] {tag(&mut v,2,k);v.extend([0,1]);}
        tag(&mut v,10,"Palette");int(&mut v,"minecraft:chest",1);v.push(0);
        tag(&mut v,7,"BlockData");v.extend([0,0,0,1,1]);
        tag(&mut v,9,"BlockEntities");v.extend([10,0,0,0,1]);
        tag(&mut v,8,"Id");string(&mut v,"minecraft:chest");
        tag(&mut v,11,"Pos");v.extend(3i32.to_be_bytes());v.extend([0;12]);
        tag(&mut v,9,"Items");v.extend([0;5]);v.extend([0,0]);
        assert_eq!(decode(&v,false).unwrap().count,1);
        v.truncate(v.len()-2);
        tag(&mut v,8,"LootTable");string(&mut v,"custom:loot");v.extend([0,0]);
        assert_eq!(decode(&v,false).unwrap().ignored,1);
    }

    #[test]
    fn portable_inventory_and_signed_loot_follow_the_rotated_block(){
        let mut c=decode(&furnished_lite(false,false),true).unwrap();
        c.cargo.insert(0,Cargo::Items(vec![Stack{slot:26,id:"minecraft:stone".into(),count:31}]));
        c.cargo.insert(1,Cargo::Loot("minecraft:chests/simple_dungeon".into(),-8_888_888_888_888));
        for turn in 0..4 {for flip in [true,false] {
            let p=crate::scene::Pose::new([0;3],turn,flip).unwrap();
            let rotated=c.oriented(p,c.palette.clone()).unwrap();
            assert_eq!(rotated.contents(crate::scene::Pose::new([0;3],0,false).unwrap()),c.contents(p));
            let copy=Blueprint::unpack(&rotated.pack()).unwrap();
            assert_eq!(copy,rotated);
            assert!(copy.same_blocks(&decode(&encode(&copy,4671).unwrap(),false).unwrap()));
        }}
        c.cargo.insert(0,Cargo::Items(vec![Stack{slot:27,id:"minecraft:stone".into(),count:1}]));
        assert!(Blueprint::unpack(&c.pack()).is_err());
        c.cargo.remove(&0);
        c.cargo.insert(1,Cargo::Loot("minecraft:chests/../bad".into(),0));
        assert!(Blueprint::unpack(&c.pack()).is_err());
    }
    #[test]
    fn partial_items_preserve_good_slots_and_never_copy_custom_data(){
        let make=|slot,count|Tag::Map(Fields::from([
            ("id".into(),Tag::Text("minecraft:stick".into())),
            ("Slot".into(),Tag::Num(slot)),("Count".into(),Tag::Num(count))]));
        let mut special=make(2,1);
        if let Tag::Map(m)=&mut special {m.insert("tag".into(),Tag::Map(Fields::from([("x".into(),Tag::Num(1))])));}
        let m=Fields::from([("Items".into(),Tag::List(vec![make(3,5),make(3,2),make(27,3),make(0,0),special]))]);
        let (data,ignored)=inventory(&m,"minecraft:chest").unwrap();
        assert_eq!(ignored,4);
        assert_eq!(data,Some(Cargo::Items(vec![Stack{slot:3,id:"minecraft:stick".into(),count:5}])));
    }

    #[test]
    fn shelf_pair_and_black_cushion_survive_all_horizontal_poses(){
        let a=Actor{kind:"minecraft:cushion".into(),pos:[1.5,0.3125,0.5],
            rot:[0.,0.],flags:0,dye:Some(15),pose:None};
        let mut c=Blueprint::build([2,1,1],vec!["minecraft:mangrove_shelf".into()],vec![1,0],vec![a],0).unwrap();
        c.cargo.insert(0,Cargo::Items(vec![
            Stack{slot:0,count:1,id:"minecraft:iron_chain".into()},
            Stack{slot:2,count:1,id:"minecraft:crimson_button".into()}]));
        for turn in 0..4 {for flip in [false,true] {
            let pose=crate::scene::Pose::new([0;3],turn,flip).unwrap();
            let rotated=c.oriented(pose,c.palette.clone()).unwrap();
            let received=Blueprint::unpack(&rotated.pack()).unwrap();
            assert_eq!(received.actors[0].dye,Some(15));
            let Cargo::Items(items)=received.cargo.values().next().unwrap() else{panic!()};
            assert_eq!(items[0].slot,0);
            assert_eq!(items[0].id,if flip {"minecraft:crimson_button"}else{"minecraft:iron_chain"});
            assert_eq!(c.contents(pose),received.contents(crate::scene::Pose::new([0;3],0,false).unwrap()));
            assert_eq!(decode(&encode(&received,5023).unwrap(),false).unwrap(),rotated);
        }}
    }

    #[test]
    fn redstone_crafter_literal_sign_roundtrip(){
        let mut c=Blueprint::new([3,1,1],vec!["minecraft:comparator".into(),"minecraft:crafter".into(),
            "minecraft:oak_wall_sign".into()],vec![1,2,3]).unwrap();
        c.cargo.insert(0,Cargo::Comparator(9));
        c.cargo.insert(1,Cargo::Crafter{disabled:511,items:vec![]});
        let front=SignSide{lines:["Storage".into(),"Iron".into(),"".into(),"".into()],dye:15,glow:true};
        c.cargo.insert(2,Cargo::Sign{front,back:SignSide::default(),waxed:true});
        for turn in 0..4 {for mirror in [false,true]{
            let p=crate::scene::Pose::new([0;3],turn,mirror).unwrap();
            let v=c.oriented(p,c.palette.clone()).unwrap();
            let wire=Blueprint::unpack(&v.pack()).unwrap();
            assert_eq!(wire,v);
            // Sponge rebuilds the palette in order of first use, which may
            // change after a mirror. Compare actual states at every position,
            // cargo, entities and omission counters, not palette numbering.
            let loaded=decode(&encode(&wire,5136).unwrap(),false).unwrap();
            assert!(loaded.same_blocks(&v));
            assert_eq!((loaded.count,loaded.omitted,loaded.ignored),(v.count,v.omitted,v.ignored));
        }}
        for invalid in [Cargo::Comparator(16),Cargo::Crafter{disabled:511,items:vec![]}] {
            let mut bad=c.clone();bad.cargo.insert(0,invalid);
            assert!(Blueprint::unpack(&bad.pack()).is_err());
        }
        let mut bad=c.clone();bad.cargo.insert(1,Cargo::Crafter{disabled:1,items:vec![
            Stack{slot:0,count:1,id:"minecraft:iron_ingot".into()}]});
        assert!(Blueprint::unpack(&bad.pack()).is_err());
        let mut side=SignSide::default();side.lines[0]=" [unsafe component]".into();
        assert!(!side.valid());
    }
    #[test]
    fn disabled_slot_conflicts_preserve_stack_and_count_a_warning(){
        let fields=Fields::from([
            ("disabled_slots".into(),Tag::Ints(vec![0,2,8])),
            ("Items".into(),Tag::List(vec![Tag::Map(Fields::from([
                ("Slot".into(),Tag::Num(2)),("count".into(),Tag::Num(1)),
                ("id".into(),Tag::Text("minecraft:iron_ingot".into()))]))])),
        ]);
        let (data,ignored)=inventory(&fields,"minecraft:crafter").unwrap();
        assert_eq!(ignored,1);
        assert_eq!(data,Some(Cargo::Crafter{disabled:257,items:vec![
            Stack{slot:2,count:1,id:"minecraft:iron_ingot".into()}]}));
    }
}
