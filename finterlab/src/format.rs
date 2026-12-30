//! Bounded Java edition NBT. Import only the portable subset of entity data.
use std::{collections::{BTreeMap,HashMap,HashSet},io::{Read,Write}};
use flate2::{bufread::GzDecoder,write::GzEncoder,Compression};
use crate::blueprint::{Actor,Decoration,Blueprint,ImportNotes,Cargo,Stack,SignSide,DYES,slots,volume,NAME,PARTS,FLAGS};

pub const FILE_MAX:usize=16*1024*1024;
const DECODED:usize=64*1024*1024;
const BAD:&str="Archivo NBT incompleto o incompatible.";
const EXTRA:&str="Datos especiales de bloque incompatibles. Revisa el plano original.";
const MISMATCH:&str="Los datos de bloque no coinciden con las posiciones del plano.";
const LARGE:&str="Archivo demasiado grande o complejo para FinterLab.";
const REGION_LIMIT:&str="Una región de Litematica excede el límite de 64 MiB de celdas. Divide el plano.";
const REGION_BOUNDS:&str="Regiones demasiado separadas para la memoria del plano.";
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
        "trapped_chest"=>"minecraft:chest",
        "barrel"=>"minecraft:barrel",
        "chiseled_bookshelf" if !state.contains("_occupied=true")=>"minecraft:chiseled_bookshelf",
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
        "bee_nest"|"beehive"=>"minecraft:beehive",
        "campfire"|"soul_campfire"=>"minecraft:campfire",
        "decorated_pot"=>"minecraft:decorated_pot",
        "bell"=>"minecraft:bell",
        "jukebox" if !state.contains("has_record=true")=>"minecraft:jukebox",
        "beacon"=>"minecraft:beacon",
        "conduit"=>"minecraft:conduit",
        "enchanting_table"=>"minecraft:enchanting_table",
        "ender_chest"=>"minecraft:ender_chest",
        "skull"|"skeleton_skull"|"skeleton_wall_skull"|"wither_skeleton_skull"|"wither_skeleton_wall_skull"|
        "zombie_head"|"zombie_wall_head"|"player_head"|"player_wall_head"|"creeper_head"|"creeper_wall_head"|
        "dragon_head"|"dragon_wall_head"|"piglin_head"|"piglin_wall_head"=>"minecraft:skull",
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

fn plain_name(tag:&Tag)->Option<String> {
    let name=match tag {
        Tag::Map(map) if map.len()==1=>map.get("text")?.text().ok()?.to_owned(),
        Tag::Text(s) if s.trim_start().starts_with(['{','"']) && s.len()<=2048=>{
            match serde_json::from_str(s).ok()? {
                serde_json::Value::String(v)=>v,
                serde_json::Value::Object(m) if m.len()==1=>m.get("text")?.as_str()?.to_owned(),
                _=>return None,
            }
        }
        Tag::Text(s)=>s.clone(),
        _=>return None,
    };
    (!name.is_empty() && crate::blueprint::literal(&name)).then_some(name)
}

#[cfg(test)]
fn inventory(tile:&Fields,state:&str)->Result<(Option<Cargo>,usize)> {
    inventory_details(tile,state,&mut ImportNotes::default())
}

fn inventory_details(tile:&Fields,state:&str,notes:&mut ImportNotes)->Result<(Option<Cargo>,usize)> {
    let mut items=BTreeMap::new();
    let mut ignored=0usize;
    let mut loot=None;
    let mut seed=None;
    let mut special=false;
    let mut pattern=false;
    let block=state.split('[').next().unwrap_or("");
    let mut signal=None;
    let mut disabled=None;
    let mut sign=[None,None];
    let mut waxed=false;
    let mut name=None;
    let nested=tile.get("Data").map(Tag::map).transpose()?;
    // Modern furnaces keep the previous fuel's total duration even when
    // idle. A nonzero remaining time or cooking progress still matters.
    let idle_furnace=|m:&Fields|matches!(block,"minecraft:furnace"|"minecraft:blast_furnace"|"minecraft:smoker")
        && matches!(m.get("lit_time_remaining"),Some(Tag::Num(0)))
        && matches!(m.get("cooking_time_spent"),Some(Tag::Num(0)))
        && matches!(m.get("Items").or_else(||m.get("items")),Some(Tag::List(v)) if v.is_empty());
    let fields=tile.iter().filter(|(k,_)|!matches!(k.as_str(),"id"|"Id"|"x"|"y"|"z"|"Pos"|"Data"));
    for (k,v) in fields.chain(nested.into_iter().flatten()) {
        match (k.as_str(),v) {
            ("CustomName",tag) if matches!(block,"minecraft:chest"|"minecraft:trapped_chest") && name.is_none()=>{
                name=plain_name(tag);
                if name.is_none() && tag.text()!=Ok("") {special=true;}
            }
            ("BrewTime"|"Fuel"|"brew_time"|"fuel",Tag::Num(0)) if block=="minecraft:brewing_stand"=>{},
            ("lit_total_time",Tag::Num(n)) if *n>0 && (idle_furnace(tile) || nested.is_some_and(idle_furnace))=>{},
            ("last_interacted_slot",Tag::Num(-1)) if block=="minecraft:chiseled_bookshelf"=>{},
            ("Bees"|"bees",Tag::List(v)) if v.is_empty() &&
                matches!(block,"minecraft:bee_nest"|"minecraft:beehive")=>{},
            ("CookingTimes"|"CookingTotalTimes",Tag::Ints(times)) if
                matches!(block,"minecraft:campfire"|"minecraft:soul_campfire") && times.len()==4 && times.iter().all(|&n|n==0)=>{},
            ("sherds",Tag::Map(sides)) if block=="minecraft:decorated_pot" && sides.len()==4 &&
                ["back","left","front","right"].iter().all(|&side|sides.get(side).and_then(|t|t.map().ok())
                    .is_some_and(|m|m.len()==1 && m.get("id").is_some_and(|id|id.text()==Ok("minecraft:brick"))))=>{},
            ("sherds",Tag::List(sides)) if block=="minecraft:decorated_pot" && sides.len()==4 &&
                sides.iter().all(|v|v.text()==Ok("minecraft:brick"))=>{},
            ("sherds",_) if block=="minecraft:decorated_pot"=>{special=true;pattern=true;}
            ("Items"|"items",Tag::List(entries))=>{
                for t in entries {
                    if let Some(s)=stack(t,slots(state)) {
                        if let std::collections::btree_map::Entry::Vacant(e)=items.entry(s.slot) {
                            e.insert(s);
                            continue;
                        }
                    }
                    ignored+=1;
                    notes.slots+=1;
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
    let named=|contents:Option<Cargo>|match name {
        Some(name)=>Some(Cargo::NamedChest{name,contents:contents.map(Box::new)}),
        None=>contents,
    };
    ignored+=usize::from(special);
    notes.pots+=usize::from(pattern);
    if let Some(id)=loot {
        let cargo=Cargo::Loot(id,seed.unwrap_or(0));
        if items.is_empty() && cargo.valid(state){return Ok((named(Some(cargo)),ignored));}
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
    Ok((named(cargo),ignored))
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

fn check_tiles(m:&Fields,clip:&mut Blueprint,seen:&mut HashSet<usize>)->Result<()> {
    for key in ["PendingBlockTicks","PendingFluidTicks"] {
        if let Some(t)=m.get(key) {
            let Tag::List(v)=t else{clip.ignored+=1;continue};
            // An import is a portable snapshot, not a replay of scheduled
            // updates from a different world. Keep the blocks and report omissions.
            clip.ignored+=v.len();
            clip.notes.ticks+=v.len();
        }
    }
    for key in ["TileEntities","BlockEntities"] {
        let Some(tag)=m.get(key) else {continue};
        let Tag::List(tiles)=tag else {clip.ignored+=1;continue};
        for t in tiles {
            if read_tile(t,clip,seen).is_err(){clip.ignored+=1;}
        }
    }
    Ok(())
}

fn read_tile(t:&Tag,clip:&mut Blueprint,seen:&mut HashSet<usize>)->Result<()> {
            let tile=t.map()?;
            let id=tile.get("id").or_else(||tile.get("Id")).ok_or(EXTRA)?.text()?;
            let pos=match tile.get("Pos") {
                Some(Tag::Ints(p))=>p.as_slice().try_into().map_err(|_|MISMATCH)?,
                None=>[get(tile,"x")?.num()?,get(tile,"y")?.num()?,get(tile,"z")?.num()?],
                _=>return Err(MISMATCH),
            };
            if (0..3).any(|i|!(0..clip.span[i]).contains(&pos[i])) {return Err(MISMATCH);}
            let index=crate::blueprint::index(clip.span,pos);
            let material=clip.data[index].checked_sub(1).ok_or(MISMATCH)?;
            let state=&clip.palette[usize::from(material)];
            if tile.get("Id").is_some_and(|alt|alt.text()!=Ok(id)){return Err(MISMATCH);}
            // Future or modded block entities can be inspected as blocks,
            // but their opaque NBT is never kept. Creative placement still
            // validates the allow-list against the live registry.
            if id=="minecraft:chiseled_bookshelf" && state.starts_with("minecraft:chiseled_bookshelf[")
                && state.contains("_occupied=true") {
                if !seen.insert(index){return Err(MISMATCH);}
                // Keep occupied slots visible in the preview. Creative placement
                // already resolves this to the empty state of the same block.
                clip.ignored+=1;
                clip.notes.shelves+=1;
                return Ok(());
            }
            let kind=default_kind(state).ok_or(EXTRA)?;
            let legacy_trapped=state.split('[').next()==Some("minecraft:trapped_chest") && id=="minecraft:trapped_chest";
            if kind!=id && !legacy_trapped && !(id=="Chest" && kind=="minecraft:chest") {return Err(MISMATCH);}
            if seen.contains(&index){return Err(MISMATCH);}
            let (cargo,ignored)=inventory_details(tile,state,&mut clip.notes)?;
            seen.insert(index);
            if let Some(c)=cargo{clip.cargo.insert(index,c);}
            clip.ignored+=ignored;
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
        Ok(cesu8::from_java_cesu8(self.take(n)?).map_err(|_|BAD)?.into_owned())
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
fn actors(m:&Fields,offset:[f64;3],span:[i32;3])->Result<(Vec<Actor>,usize)> {
    let (actors,omitted,_)=actors_with_ids(m,offset,span)?;
    Ok((actors,omitted))
}
// UUIDs are used only to deduplicate overlapping regions, never exported
// or sent to the game. Older long-pair and current int-array encodings.
type EntityId=[i32;4];
fn entity_id(data:&Fields)->Option<EntityId>{
    if let Some(Tag::Ints(v))=data.get("UUID"){return v.as_slice().try_into().ok();}
    if let (Some(Tag::Long(a)),Some(Tag::Long(b)))=(data.get("UUIDMost"),data.get("UUIDLeast")){
        return Some([(*a>>32) as i32,*a as i32,(*b>>32) as i32,*b as i32]);
    }
    None
}
// Only a bounded typed subset; do not transfer arbitrary EntityData,
    // passengers, commands, component compounds or world UUIDs.
fn decoration(id:&str,data:&Fields,offset:[f64;3])->Option<Decoration> {
    let anchor=||->Option<[i32;3]>{
        let a:[i32;3]=match data.get("block_pos"){
            Some(Tag::Ints(a))=>a.as_slice().try_into().ok()?,
            None=>[data.get("TileX")?.num().ok()?,data.get("TileY")?.num().ok()?,data.get("TileZ")?.num().ok()?],
            _=>return None
        };
        Some([a[0].checked_add(offset[0] as i32)?,a[1].checked_add(offset[1] as i32)?,a[2].checked_add(offset[2] as i32)?])
    };
    let byte=|key:&str|u8::try_from(data.get(key)?.num().ok()?).ok();
    match id {
        "minecraft:painting"=>Some(Decoration::Painting{anchor:anchor()?,facing:byte("facing")?,
            variant:data.get("variant")?.text().ok()?.to_owned()}),
        "minecraft:item_frame"|"minecraft:glow_item_frame"=>{
            let item=match data.get("Item"){
                None=>None,
                Some(t)=>{
                    let m=t.map().ok()?;
                    if !m.iter().all(|(k,v)|match (k.as_str(),v){
                        ("id",Tag::Text(_))=>true,
                        ("Count"|"count",Tag::Num(1))=>true,
                        ("components"|"tag",Tag::Map(m))=>m.is_empty(),_=>false
                    }){return None;}
                    Some(m.get("id")?.text().ok()?.to_owned())
                }
            };
            let rotation=if data.contains_key("ItemRotation"){byte("ItemRotation")?}else{0};
            Some(Decoration::Frame{anchor:anchor()?,facing:byte("Facing")?,rotation,item})
        }
        "minecraft:hopper_minecart"|"minecraft:chest_minecart"=>{
            // A cart is atomic: never replace unsupported loot with an empty cart.
            if (data.contains_key("Items") && data.contains_key("items")) ||
                ["LootTable","loot_table","LootTableSeed","loot_table_seed"].iter().any(|k|data.contains_key(*k)) ||
                data.get("Enabled").is_some_and(|t|t.num()!=Ok(1)){return None;}
            let name=match data.get("CustomName") {
                None=>None,Some(Tag::Text(s)) if s.is_empty()=>None,Some(t)=>Some(plain_name(t)?)
            };
            let mut items=Vec::new();
            if let Some(t)=data.get("Items").or_else(||data.get("items")) {
                let Tag::List(entries)=t else{return None};
                let capacity=crate::blueprint::cart_slots(id);
                if entries.len()>usize::from(capacity){return None;}
                for t in entries {items.push(stack(t,capacity)?);}
                items.sort_unstable_by_key(|s|s.slot);
                if items.windows(2).any(|p|p[0].slot==p[1].slot){return None;}
            }
            Some(Decoration::Minecart{name,items})
        }
        _=>None
    }
}
fn actors_with_ids(m:&Fields,offset:[f64;3],span:[i32;3])->Result<(Vec<Actor>,usize,Vec<Option<EntityId>>)> {
    let Some(entries)=m.get("Entities") else {return Ok((vec![],0,vec![]))};
    let Tag::List(entries)=entries else {return Ok((vec![],1,vec![]))};
    let mut actors=Vec::new();
    let mut ids=Vec::new();
    for entry in entries {
        if let Ok((actor,id))=read_actor(entry,offset,span) {
            actors.push(actor);
            ids.push(id);
        }
    }
    let omitted=entries.len()-actors.len();
    Ok((actors,omitted,ids))
}
fn read_actor(entry:&Tag,offset:[f64;3],span:[i32;3])->Result<(Actor,Option<EntityId>)> {
        let outer=entry.map()?;
        let data=outer.get("Data").or_else(||outer.get("EntityData")).map(Tag::map).transpose()?.unwrap_or(outer);
        let id=outer.get("Id").or_else(||outer.get("id")).or_else(||data.get("id")).ok_or(BAD)?.text()?;
        if !Actor::supported(id){return Err(EXTRA);}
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
            let index=DYES.iter().position(|&s|s==color).ok_or(BAD)?;
            Some(index as u8)
        } else {None};
        let detail=decoration(id,data,offset);
        let a=Actor{kind:id.to_owned(),pos,rot,flags,pose,dye,detail};
        // An invalid or unsupported optional decoration does not make the
        // whole structure unusable. Report it as an omitted entity instead.
        if !a.valid(span){return Err(BAD);}
        Ok((a,entity_id(data).or_else(||entity_id(outer))))
}

fn import_volume(span:[i32;3])->Result<usize> {
    let n=volume(span)?;
    if n>DECODED/size_of::<crate::blueprint::Cell>() {return Err(LARGE);}
    Ok(n)
}

fn valid_state(name:&str)->bool {
    !name.is_empty() && name.len()<=NAME &&
        name.bytes().all(|b|b.is_ascii_alphanumeric() || b":/_.-[]=,".contains(&b))
}

fn imported<'a>(span:[i32;3],states:impl Iterator<Item=Result<&'a str>>,actors:Vec<Actor>,
                omitted:usize,allow_empty:bool)->Result<Blueprint> {
    let mut skipped=0;
    let names=states.map(|s|s.map(|name|if name.is_empty(){skipped+=1;"air"}else{name}));
    let mut clip=Blueprint::indexed_region(span,names,actors,omitted,allow_empty)?;
    clip.skipped_blocks=skipped;
    normalize_lecterns(&mut clip);
    Ok(clip)
}

// MCEdit Alpha uses pre-flattening IDs. Only translate known combinations;
// high bits from AddBlocks must never alias a vanilla low byte.
fn legacy_state(id:u16,meta:u8)->Option<String> {
    let wood=["oak","spruce","birch","jungle","acacia","dark_oak"];
    let m=usize::from(meta);
    let name=match id {
        1=>*["stone","granite","polished_granite","diorite","polished_diorite","andesite","polished_andesite"].get(m)?,
        3=>*["dirt","coarse_dirt","podzol"].get(m)?,
        5=>return Some(format!("minecraft:{}_planks",wood.get(m)?)),
        12=>*["sand","red_sand"].get(m)?,
        17|162 if m<16=>{
            let species=wood.get((if id==162 {4}else{0})+(m&3))?;
            return Some(if m>=12 {format!("minecraft:{species}_wood")}
                else {format!("minecraft:{species}_log[axis={}]",["y","x","z"][m>>2])});
        }
        35|95|159|160|171|251|252=>{
            let suffix=match id {35=>"wool",95=>"stained_glass",159=>"terracotta",160=>"stained_glass_pane",
                171=>"carpet",251=>"concrete",_=>"concrete_powder"};
            return Some(format!("minecraft:{}_{suffix}",DYES.get(m)?));
        }
        53|67|108|109|114|128|134|135|136|156|163|164|180|203 if m<8=>{
            let part=match id {53=>"oak",67=>"cobblestone",108=>"brick",109=>"stone_brick",114=>"nether_brick",
                128=>"sandstone",134=>"spruce",135=>"birch",136=>"jungle",156=>"quartz",163=>"acacia",
                164=>"dark_oak",180=>"red_sandstone",_=>"purpur"};
            return Some(format!("minecraft:{part}_stairs[facing={},half={}]",
                ["east","west","south","north"][m&3],if m<4 {"bottom"}else{"top"}));
        }
        54|146 if (2..=5).contains(&m)=>return Some(format!("minecraft:{}[facing={}]",
            if id==54 {"chest"}else{"trapped_chest"},["north","south","west","east"][m-2])),
        98=>*["stone_bricks","mossy_stone_bricks","cracked_stone_bricks","chiseled_stone_bricks"].get(m)?,
        125|126 if m<16=>return Some(format!("minecraft:{}_slab[type={}]",
            wood.get(m&7)?,if id==125 {"double"}else if m<8 {"bottom"}else{"top"})),
        _ if m!=0=>return None,
        0=>"air",2=>"grass_block",4=>"cobblestone",7=>"bedrock",13=>"gravel",14=>"gold_ore",
        15=>"iron_ore",16=>"coal_ore",20=>"glass",21=>"lapis_ore",22=>"lapis_block",24=>"sandstone",
        30=>"cobweb",41=>"gold_block",42=>"iron_block",45=>"bricks",47=>"bookshelf",48=>"mossy_cobblestone",
        49=>"obsidian",54=>"chest",56=>"diamond_ore",57=>"diamond_block",58=>"crafting_table",
        79=>"ice",80=>"snow_block",82=>"clay",85=>"oak_fence",87=>"netherrack",88=>"soul_sand",
        89=>"glowstone",101=>"iron_bars",102=>"glass_pane",103=>"melon",112=>"nether_bricks",
        121=>"end_stone",129=>"emerald_ore",133=>"emerald_block",152=>"redstone_block",155=>"quartz_block",
        169=>"sea_lantern",172=>"terracotta",173=>"coal_block",174=>"packed_ice",201=>"purpur_block",
        206=>"end_stone_bricks",213=>"magma_block",215=>"red_nether_bricks",_=>return None,
    };
    Some(format!("minecraft:{name}"))
}

fn legacy(m:&Fields,span:[i32;3],count:usize)->Result<Blueprint> {
    if m.get("Materials").is_some_and(|v|v.text()!=Ok("Alpha")) {return Err("Se requiere .schematic Alpha.");}
    let (Tag::Bytes(ids),Tag::Bytes(data))=(get(m,"Blocks")?,get(m,"Data")?) else{return Err(BAD)};
    if ids.len()!=count || data.len()!=count {return Err(BAD);}
    let extra=match m.get("AddBlocks") {
        None=>None,Some(Tag::Bytes(b)) if b.len()==count.div_ceil(2)=>Some(b),_=>return Err(BAD)
    };
    let code=|i:usize|{
        let hi=extra.map_or(0,|v|(v[i/2]>>(4*(i%2)))&15);
        ((u16::from(hi)<<8)|u16::from(ids[i]),data[i])
    };
    let mut palette=HashMap::new();
    for i in 0..count {
        let (id,meta)=code(i);
        if id<256 && meta<16 {palette.entry((id,meta)).or_insert_with(||legacy_state(id,meta).unwrap_or_default());}
    }
    let (actors,omitted)=actors(m,[0.;3],span)?;
    let states=(0..count).map(|i|Ok(palette.get(&code(i)).map_or("",String::as_str)));
    let mut clip=imported(span,states,actors,omitted,false)?;
    check_tiles(m,&mut clip,&mut HashSet::new())?;
    Ok(clip)
}

fn sponge(m:&Fields)->Result<Blueprint> {
    let m=match m.get("Schematic"){Some(t)=>t.map()?,None=>m};
    let span=[get(m,"Width")?.num()?,get(m,"Height")?.num()?,get(m,"Length")?.num()?];
    let count=import_volume(span)?;
    if matches!(m.get("Blocks"),Some(Tag::Bytes(_))) {return legacy(m,span,count);}
    let (blocks,key)=match get(m,"Version")?.num()? {
        1|2=>(m,"BlockData"),3=>(get(m,"Blocks")?.map()?,"Data"),
        _=>return Err("Usa Sponge .schem v1–3 o .schematic Alpha."),
    };
    let mut palette=BTreeMap::new();
    for (name,id) in get(blocks,"Palette")?.map()? {
        let Ok(id)=id.num() else {continue};
        let name=if valid_state(name){name.as_str()}else{""};
        if palette.insert(id,name).is_some(){palette.insert(id,"");}
    }
    let Tag::Bytes(data)=get(blocks,key)? else {return Err(BAD)};
    let mut bytes=data.iter().copied();
    if count>data.len(){return Err(BAD);}
    let (actors,omitted)=actors(m,[0.;3],span)?;
    let states=(0..count).map(|_| {
        let mut id=0_i32;
        for shift in (0..=28).step_by(7) {
            let b=bytes.next().ok_or(BAD)?;
            if shift==28 && b>7 {return Err(BAD);}
            id|=i32::from(b&127)<<shift;
            if b<128 {break;}
        }
        Ok(palette.get(&id).copied().unwrap_or(""))
    });
    let mut clip=imported(span,states,actors,omitted,false)?;
    if bytes.next().is_some(){return Err(BAD);}
    let mut seen=std::collections::HashSet::new();
    check_tiles(m,&mut clip,&mut seen)?;
    if key=="Data" {check_tiles(blocks,&mut clip,&mut seen)?;}
    Ok(clip)
}

fn xyz(m:&Fields)->Result<[i32;3]> {Ok([get(m,"x")?.num()?,get(m,"y")?.num()?,get(m,"z")?.num()?])}
// Check the packed grid before allowing a region to extend the combined
// bounds. A missing or short array must not reserve an empty gap in memory.
struct LiteGrid<'a> {
    signed:[i32;3], span:[i32;3], count:usize,
    entries:&'a [Tag], words:&'a [u64], bits:usize,
}
fn lite_grid(r:&Fields)->Result<LiteGrid<'_>>{
    let signed=xyz(get(r,"Size")?.map()?)?;
    if signed.contains(&0){return Err(BAD);}
    let Tag::List(entries)=get(r,"BlockStatePalette")? else {return Err(BAD)};
    let Tag::Longs(words)=get(r,"BlockStates")? else {return Err(BAD)};
    // Reject a structurally unusable palette before it can expand the bounds.
    // Individual unsupported states still follow the per-cell omission policy.
    if !entries.iter().any(|entry|lite_state(entry).is_ok_and(|name|valid_state(&name))) {return Err(BAD);}
    let [x,y,z]=signed;
    let span=[x.checked_abs().ok_or(REGION_LIMIT)?,y.checked_abs().ok_or(REGION_LIMIT)?,z.checked_abs().ok_or(REGION_LIMIT)?];
    let count=import_volume(span).map_err(|_|REGION_LIMIT)?;
    let bits=((usize::BITS-(entries.len()-1).leading_zeros()) as usize).max(2);
    if words.len()!=count.checked_mul(bits).ok_or(BAD)?.div_ceil(64){return Err(BAD);}
    Ok(LiteGrid{signed,span,count,entries,words,bits})
}
fn lite_state(state:&Tag)->Result<String> {
        if let Tag::Text(name)=state {return Ok(name.clone());}
        let fields=state.map()?;
        let mut name=fields.get("Name").or_else(||fields.get("id")).ok_or(BAD)?.text()?.to_string();
        if let Some(props)=fields.get("Properties").or_else(||fields.get("properties")) {
            let mut pairs=Vec::new();
            for (k,v) in props.map()? {pairs.push(format!("{k}={}",v.text()?));}
            if !pairs.is_empty() {name.push_str(&format!("[{}]",pairs.join(",")));}
        }
        Ok(name)
}
fn lite_region(r:&Fields,grid:LiteGrid<'_>,allow_empty:bool)->Result<(Blueprint,Vec<Option<EntityId>>)>{
    let LiteGrid{signed,span,count,entries,words,bits}=grid;
    let palette:Vec<_>=entries.iter().map(|t|lite_state(t).ok().filter(|s|valid_state(s)).unwrap_or_default()).collect();
    let names=(0..count).map(|i| {
        let (j,s)=(i*bits/64,i*bits%64);
        let mut id=words[j]>>s;
        if s+bits>64 {id|=words[j+1]<<(64-s);}
        let id=(id&((1<<bits)-1)) as usize;
        Ok(palette.get(id).map_or("",String::as_str))
    });
    // Litematica stores entity offsets from the first (signed) corner.
    let mut offset=[0.;3];
    for i in 0..3 {
        if signed[i]<0 {offset[i]=(span[i]-1) as f64;}
    }
    let (actors,omitted,ids)=actors_with_ids(r,offset,span)?;
    let mut clip=imported(span,names,actors,omitted,allow_empty)?;
    check_tiles(r,&mut clip,&mut HashSet::new())?;
    Ok((clip,ids))
}

#[cfg(test)]
fn litematic(m:&Fields)->Result<Blueprint> {
    lite_resolved(m,&mut |_,_|Ok(()))
}
type Resolver<'a>=dyn FnMut(&mut Blueprint,Option<i32>)->Result<()>+'a;
fn resolve_version(clip:&mut Blueprint,version:Option<&Tag>,resolve:&mut Resolver<'_>)->Result<()> {
    let source=version.and_then(|v|v.num().ok()).filter(|&v|v>=0);
    if version.is_some() && source.is_none(){clip.ignored+=1;}
    resolve(clip,source)
}
fn lite_resolved(m:&Fields,resolve:&mut Resolver<'_>)->Result<Blueprint> {
    use crate::blueprint::{Cell,local,index};
    let regions=get(m,"Regions")?.map()?;
    let version=m.get("MinecraftDataVersion");
    if regions.len()==1{
        let r=regions.values().next().ok_or(BAD)?.map()?;
        let mut clip=lite_region(r,lite_grid(r)?,false)?.0;
        resolve_version(&mut clip,r.get("DataVersion").or(version),resolve)?;
        return Ok(clip);
    }
    if regions.is_empty(){return Err(BAD);}
    // Positions are signed first corners relative to the same schematic origin.
    // Compute exclusive maxima in i64 before converting to the combined grid.
    let mut parts=Vec::new();
    let mut min=[i64::MAX;3];
    let mut max=[i64::MIN;3];
    let mut skipped_regions=0;
    for value in regions.values(){
        let Ok(r)=value.map() else {skipped_regions+=1;continue};
        let Ok(origin)=get(r,"Position").and_then(Tag::map).and_then(xyz) else {skipped_regions+=1;continue};
        // A valid but oversized region is not a corrupt one. Refuse the
        // whole import rather than silently dropping part of the build.
        let grid=match lite_grid(r) {
            Ok(grid)=>grid,
            Err(BAD)=>{skipped_regions+=1;continue;}
            Err(e)=>return Err(e),
        };
        let (signed,span)=(grid.signed,grid.span);
        let origin=origin.map(i64::from);
        let low: [i64;3]=std::array::from_fn(|i|origin[i]+i64::from(signed[i].min(0))+i64::from(signed[i]<0));
        for i in 0..3{min[i]=min[i].min(low[i]);max[i]=max[i].max(low[i]+i64::from(span[i]));}
        parts.push((r,low,grid));
    }
    if parts.is_empty(){return Err(BAD);}
    let span=[i32::try_from(max[0]-min[0]).map_err(|_|REGION_BOUNDS)?,
        i32::try_from(max[1]-min[1]).map_err(|_|REGION_BOUNDS)?,i32::try_from(max[2]-min[2]).map_err(|_|REGION_BOUNDS)?];
    // A tiny sparse file can imply a huge dense bounding box. Bound that
    // allocation to the existing expanded-NBT memory budget.
    let n=import_volume(span).map_err(|_|REGION_BOUNDS)?;
    let mut data=Vec::<Cell>::new();data.try_reserve_exact(n).map_err(|_|LARGE)?;data.resize(n,0);
    let mut palette=Vec::<String>::new();
    let mut lookup=HashMap::<String,Cell>::new();
    let mut cargo=crate::blueprint::CargoMap::new();
    let mut actors=Vec::new();let mut ignored=0;let mut omitted=0;let mut skipped=0;
    let mut adjusted=0;
    let mut notes=ImportNotes::default();
    let mut first_unknown=None;
    let mut unresolved=BTreeMap::new();
    let mut uuids=HashSet::new();
    // Older files sometimes lack UUIDs. Count equivalent entities per region
    // (not globally) so a pair of identical mobs in one region is not collapsed.
    let mut prior_counts=HashMap::<String,usize>::new();
    for (r,low,grid) in parts {
        let (mut clip,ids)=lite_region(r,grid,true)?;
        resolve_version(&mut clip,r.get("DataVersion").or(version),resolve)?;
        adjusted+=clip.adjusted_states;
        if first_unknown.is_none(){first_unknown=clip.first_unknown;}
        skipped+=clip.skipped_blocks;
        let delta: [i32;3]=std::array::from_fn(|i|(low[i]-min[i]) as i32);
        let base=delta;
        for (i,label) in clip.unresolved {
            if unresolved.len()>=crate::blueprint::MAX_RECORDS {break;}
            let q=local(clip.span,i);
            let j=index(span,std::array::from_fn(|k|q[k]+base[k]));
            if data[j]==0 {unresolved.entry(j).or_insert(label);}
        }
        notes.merge(clip.notes);
        ignored+=clip.ignored;omitted+=clip.omitted;
        for (i,&id) in clip.data.iter().enumerate(){
            if id==0{continue;}
            let q=local(clip.span,i);
            let j=index(span,std::array::from_fn(|k|q[k]+base[k]));
            let name=&clip.palette[usize::from(id)-1];
            // Region names are ordered. First non-air wins at conflicting
            // positions; identical overlaps can still contribute missing cargo.
            if data[j]!=0{
                if &palette[usize::from(data[j])-1]!=name {
                    ignored+=1+clip.cargo.get(&i).map_or(0,Cargo::units);
                    continue;
                }
            }else{
                let global=if let Some(&id)=lookup.get(name){id}else{
                    let id=Cell::try_from(palette.len()+1).map_err(|_|LARGE)?;
                    palette.push(name.clone());lookup.insert(name.clone(),id);id
                };
                data[j]=global;
            }
            if let Some(c)=clip.cargo.get(&i){
                use std::collections::btree_map::Entry;
                match cargo.entry(j){
                    Entry::Vacant(v)=>{v.insert(c.clone());}
                    Entry::Occupied(v)=>{if v.get()!=c{ignored+=c.units();}}
                }
            }
        }
        let mut local_counts=HashMap::<String,usize>::new();
        for (mut a,id) in clip.actors.into_iter().zip(ids){
            a.shift(base);
            if let Some(id)=id{
                if !uuids.insert(id){continue;}
            }else{
                // Actor carries only portable finite values. Include all
                // attributes in the identity used for UUID-less records.
                let key=format!("{a:?}");
                let count=local_counts.entry(key.clone()).or_default();
                *count+=1;
                if *count<=prior_counts.get(&key).copied().unwrap_or(0){continue;}
            }
            actors.push(a);
        }
        for (key,count) in local_counts {
            let prior=prior_counts.entry(key).or_default();*prior=(*prior).max(count);
        }
    }
    unresolved.retain(|&j,_|data[j]==0);
    let mut out=Blueprint::build_inner(span,palette,data,actors,omitted,!unresolved.is_empty())?;
    out.unresolved=unresolved;
    out.cargo=cargo;out.ignored=ignored;out.notes=notes;out.skipped_blocks=skipped;
    out.adjusted_states=adjusted;out.first_unknown=first_unknown;out.skipped_regions=skipped_regions;
    Ok(out)
}

pub fn decode(input:&[u8],lite:bool)->Result<Blueprint> {
    decode_with(input,lite,&mut |_,_|Ok(()))
}
pub fn decode_with(input:&[u8],lite:bool,resolve:&mut Resolver<'_>)->Result<Blueprint> {
    if input.len()>FILE_MAX {return Err(LARGE);}
    let mut buf=Vec::new();
    let rest=if input.starts_with(&[31,139]) {
        // The BufRead decoder consumes only the first member of the slice.
        let mut gz=GzDecoder::new(input);
        (&mut gz).take(DECODED as u64+1).read_to_end(&mut buf).map_err(|_|BAD)?;
        if buf.len()>DECODED {return Err(LARGE);}
        if !gz.into_inner().is_empty(){return Err(BAD);}
        &buf[..]
    } else {input};
    let mut reader=Reader{rest,budget:crate::blueprint::MAX_RECORDS};
    if reader.byte()?!=10 {return Err(BAD);}
    reader.text()?;
    let root=reader.read(10,0)?;
    if !reader.rest.is_empty(){return Err(BAD);}
    drop(buf);
    let m=root.map()?;
    let clip=if lite {
        lite_resolved(m,resolve)?
    } else {
        let inner=m.get("Schematic").map(Tag::map).transpose()?.unwrap_or(m);
        let mut clip=sponge(m)?;
        resolve_version(&mut clip,inner.get("DataVersion"),resolve)?;
        clip
    };
    if clip.count==0 && clip.actors.is_empty() && clip.unresolved.is_empty(){return Err("Ningún bloque ni entidad compatible con este registro.");}
    Ok(clip)
}

fn string(out:&mut Vec<u8>,s:&str) {
    let encoded=cesu8::to_java_cesu8(s);
    out.extend_from_slice(&(encoded.len() as u16).to_be_bytes());
    out.extend_from_slice(&encoded);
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
        for (&i,cargo) in &clip.cargo {
            let Some(kind)=clip.data.get(i).and_then(|&cell|cell.checked_sub(1))
                .and_then(|m|kinds.get(usize::from(m)).copied()).flatten() else {continue};
            tag(&mut out,8,"Id");string(&mut out,kind);
            tag(&mut out,11,"Pos");out.extend(3i32.to_be_bytes());
            for x in crate::blueprint::local(clip.span,i) {out.extend(x.to_be_bytes());}
            tag(&mut out,10,"Data");
            let cargo=if let Cargo::NamedChest{name,contents}=cargo {
                tag(&mut out,8,"CustomName");string(&mut out,name);
                contents.as_deref()
            }else{Some(cargo)};
            match cargo {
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
                Some(Cargo::NamedChest{..})=>return Err(BAD),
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
        let write_anchor=|out:&mut Vec<u8>,anchor:&[i32;3]|{
            tag(out,11,"block_pos");out.extend(3i32.to_be_bytes());for x in anchor {out.extend(x.to_be_bytes());}
        };
        match &a.detail {
            Some(Decoration::Painting{anchor,facing,variant})=>{
                write_anchor(&mut out,anchor);tag(&mut out,1,"facing");out.push(*facing);
                tag(&mut out,8,"variant");string(&mut out,variant);
            }
            Some(Decoration::Frame{anchor,facing,rotation,item})=>{
                write_anchor(&mut out,anchor);tag(&mut out,1,"Facing");out.push(*facing);
                tag(&mut out,1,"ItemRotation");out.push(*rotation);
                if let Some(id)=item {tag(&mut out,10,"Item");tag(&mut out,8,"id");string(&mut out,id);int(&mut out,"count",1);out.push(0);}
            }
            Some(Decoration::Minecart{name,items})=>{
                if let Some(name)=name {tag(&mut out,8,"CustomName");string(&mut out,name);}
                if !items.is_empty(){encode_stacks(&mut out,items);}
            }
            None=>{}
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
    let bytes=gz.finish().map_err(|_|BAD)?;
    // `decode` rejects files above FILE_MAX; never emit one it cannot read.
    if bytes.len()>FILE_MAX {return Err(LARGE);}
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alpha_addblocks_and_metadata_never_alias_other_materials(){
        let mut v=Vec::new();
        tag(&mut v,10,"Schematic");
        for (k,n) in [("Width",5),("Height",1),("Length",1)] {int(&mut v,k,n);}
        tag(&mut v,8,"Materials");string(&mut v,"Alpha");
        for (key,data) in [("Blocks",&[1,1,17,53,35][..]),("Data",&[0,0,5,6,14]),("AddBlocks",&[16,0,0])] {
            tag(&mut v,7,key);v.extend((data.len() as i32).to_be_bytes());v.extend(data);
        }
        v.push(0);
        let c=decode(&v,false).unwrap();
        assert_eq!(c.data,[1,0,2,3,4]);
        assert_eq!(c.skipped_blocks,1);
        assert_eq!(c.palette,["minecraft:stone","minecraft:spruce_log[axis=x]",
            "minecraft:oak_stairs[facing=south,half=top]","minecraft:red_wool"]);
        for i in 0..v.len(){assert!(decode(&v[..i],false).is_err());}
        assert!(import_volume([16_777_217,1,2]).is_err());
    }
    #[test]
    fn mixed_lite_versions_skip_bad_regions_entities_and_unknown_states_before_merge(){
        let mut first=lite_part([-8,2,3],[-3,1,1],&["stone","future_block"],&[0,1,3]);
        first.insert("DataVersion".into(),Tag::Num(3105));
        first.insert("Entities".into(),Tag::List(vec![Tag::Num(1),lite_pig(f64::NAN,None),
            lite_pig(-1.5,None),lite_pig(50.,None)]));
        let second=lite_part([-9,2,3],[1;3],&["gold_block"],&[0]);
        let root=Fields::from([("MinecraftDataVersion".into(),Tag::Num(4671)),
            ("Regions".into(),Tag::Map(Fields::from([
                ("a".into(),Tag::Map(first)),("b".into(),Tag::Map(second)),("c".into(),Tag::Map(Fields::new()))
            ])))]);
        let mut versions=vec![];
        let c=lite_resolved(&root,&mut |clip,v|{
            versions.push(v);
            clip.resolve_import(|s|(!s.contains("future")).then(||(s.to_owned(),false)))
        }).unwrap();
        assert_eq!(versions,[Some(3105),Some(4671)]);
        assert_eq!(c.data,[1,2,0]);
        assert_eq!((c.count,c.skipped_blocks,c.skipped_regions,c.actors.len(),c.omitted),(2,2,1,1,3));
        assert!(c.cargo_notice(crate::lang::Language::Spanish).contains("future_block"));
    }
    #[test]
    fn sponge_version_and_ambiguous_palette_are_handled_per_cell(){
        for v in [1,2] {
            let mut b=Vec::new();
            tag(&mut b,10,"Schematic");int(&mut b,"Version",v);int(&mut b,"DataVersion",99999);
            for (k,n) in [("Width",4),("Height",1),("Length",1)]{int(&mut b,k,n);}
            tag(&mut b,10,"Palette");
            for (s,n) in [("stone",0),("invalid id",1),("glass",2),("dirt",2)]{int(&mut b,s,n);}
            b.push(0);tag(&mut b,7,"BlockData");b.extend([0,0,0,4,0,1,2,3,0]);
            let c=decode_with(&b,false,&mut |_,ver|{assert_eq!(ver,Some(99999));Ok(())}).unwrap();
            assert_eq!(c.data,[1,0,0,0]);
            assert_eq!(c.skipped_blocks,3);
        }
    }
    #[test]
    fn named_chests_and_loaded_carts_survive_wire_and_sponge(){
        let name="Piedra 🪨";
        let json=Tag::Text(r#"{"text":"Piedra 🪨"}"#.into());
        assert_eq!(plain_name(&json).as_deref(),Some(name));
        assert!(plain_name(&Tag::Text(r#"{"text":"x","clickEvent":{}}"#.into())).is_none());
        let row=|slot|Tag::Map(Fields::from([("Slot".into(),Tag::Num(slot)),("count".into(),Tag::Num(7)),
            ("id".into(),Tag::Text("minecraft:stone".into()))]));
        let mut tile=Fields::from([("CustomName".into(),json),("Items".into(),Tag::List(vec![row(4)]))]);
        let (cargo,lost)=inventory(&tile,"minecraft:trapped_chest").unwrap();
        assert_eq!(lost,0);
        assert_eq!(cargo.as_ref().unwrap().units(),2);
        let kind="minecraft:hopper_minecart";
        let actor=Actor{kind:kind.into(),pos:[0.5;3],rot:[0.;2],flags:0,dye:None,pose:None,detail:decoration(kind,&tile,[0.;3])};
        let mut clip=Blueprint::build([2,1,1],vec!["minecraft:trapped_chest".into()],vec![1,1],vec![actor],0).unwrap();
        clip.cargo.insert(0,cargo.unwrap());
        tile.remove("Items");
        tile.insert("LootTable".into(),Tag::Text("minecraft:chests/simple_dungeon".into()));
        clip.cargo.insert(1,inventory(&tile,"minecraft:trapped_chest").unwrap().0.unwrap());
        assert!(decoration(kind,&tile,[0.;3]).is_none());
        tile.remove("LootTable");
        tile.insert("Items".into(),Tag::List(vec![row(5)]));
        assert!(decoration(kind,&tile,[0.;3]).is_none());
        assert!(decoration("minecraft:chest_minecart",&tile,[0.;3]).is_some());
        let wire=clip.pack();
        for i in 0..wire.len(){assert!(Blueprint::unpack(&wire[..i]).is_err());}
        assert_eq!(Blueprint::unpack(&wire).unwrap(),clip);
        assert_eq!(decode(&encode(&clip,4671).unwrap(),false).unwrap(),clip);
        clip.resolve_import(|_|None).unwrap();
        assert!(clip.cargo.is_empty());
        assert_eq!((clip.count,clip.skipped_blocks,clip.ignored),(0,2,4));
    }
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
        let mut trailing=bytes.clone();
        trailing.extend_from_slice(&[1,2,3,4]);
        assert!(decode(&trailing,false).is_err());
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
        assert_eq!(decode(&v,false).unwrap().ignored,1);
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
        let sponge=decode(&encode(&c,5023).unwrap(),false).unwrap();
        assert!(sponge.same_blocks(&c));
        assert_eq!(sponge.palette,["minecraft:oak_log[axis=x]"]);
    }
    fn lite_part(pos:[i32;3],size:[i32;3],names:&[&str],indices:&[u64])->Fields{
        fn xyz_tag(p:[i32;3])->Tag {
            Tag::Map(["x","y","z"].into_iter().zip(p).map(|(k,n)|(k.into(),Tag::Num(n))).collect())
        }
        let palette=names.iter().map(|n|Tag::Map(Fields::from([("Name".into(),Tag::Text(format!("minecraft:{n}")))]))).collect();
        assert!(names.len()<=4 && indices.len()<=32);
        let word=indices.iter().enumerate().fold(0u64,|v,(i,&id)|v|(id<<(2*i)));
        Fields::from([("Position".into(),xyz_tag(pos)),("Size".into(),xyz_tag(size)),
            ("BlockStatePalette".into(),Tag::List(palette)),("BlockStates".into(),Tag::Longs(vec![word]))])
    }
    fn lite_pig(x:f64,id:Option<i32>)->Tag {
        let mut m=Fields::from([("id".into(),Tag::Text("minecraft:pig".into())),
            ("Pos".into(),Tag::List([x,0.,0.5].into_iter().map(Tag::Real).collect()))]);
        if let Some(id)=id{m.insert("UUID".into(),Tag::Ints(vec![1,2,3,id]));}
        Tag::Map(m)
    }
    #[test]
    fn multiple_lite_regions_merge_signed_positions_palettes_cargo_and_entities(){
        // A occupies x=-3,-2,-1. B starts at x=1, extends to x=-2.
        // First non-air wins, air never erases, identical records combine.
        let mut a=lite_part([-3,2,-5],[3,1,1],&["air","stone","chest"],&[1,2,0]);
        let mut b=lite_part([1,2,-5],[-4,1,1],&["air","chest","stone","glass"],&[1,3,0,2]);
        b.insert("TileEntities".into(),Tag::List(vec![Tag::Map(Fields::from([
            ("id".into(),Tag::Text("minecraft:chest".into())),("x".into(),Tag::Num(0)),
            ("y".into(),Tag::Num(0)),("z".into(),Tag::Num(0)),
            ("Items".into(),Tag::List(vec![Tag::Map(Fields::from([
                ("Slot".into(),Tag::Num(1)),("count".into(),Tag::Num(2)),("id".into(),Tag::Text("minecraft:iron_ingot".into()))
            ]))]))
        ]))]));
        a.insert("Entities".into(),Tag::List(vec![lite_pig(1.5,Some(9)),lite_pig(1.5,None),lite_pig(1.5,None)]));
        b.insert("Entities".into(),Tag::List(vec![lite_pig(-2.5,Some(9)),lite_pig(-2.5,Some(10)),lite_pig(-2.5,None)]));
        let air=lite_part([3,2,-5],[1,1,1],&["air"],&[0]);
        let root=Fields::from([("Regions".into(),Tag::Map(Fields::from([
            ("A".into(),Tag::Map(a)),("B".into(),Tag::Map(b)),("C".into(),Tag::Map(air))
        ])))]);
        let clip=litematic(&root).unwrap();
        assert_eq!(clip.span,[7,1,1]);
        let states=clip.data.iter().map(|&id|id.checked_sub(1).map(|i|clip.palette[i as usize].as_str())).collect::<Vec<_>>();
        assert_eq!(states,[Some("minecraft:stone"),Some("minecraft:chest"),Some("minecraft:glass"),None,Some("minecraft:stone"),None,None]);
        assert_eq!(clip.count,4);
        assert_eq!(clip.cargo[&1],Cargo::Items(vec![Stack{slot:1,id:"minecraft:iron_ingot".into(),count:2}]));
        assert_eq!(clip.actors.len(),4);
        assert!(clip.actors.iter().all(|a|a.pos==[1.5,0.,0.5]));
        assert!(clip.same_blocks(&Blueprint::unpack(&clip.pack()).unwrap()));
        assert!(clip.same_blocks(&decode(&encode(&clip,5136).unwrap(),false).unwrap()));
        for turn in 0..4 {for mirror in [false,true]{
            let pose=crate::scene::Pose::new([0;3],turn,mirror).unwrap();
            let rotated=clip.oriented(pose,clip.palette.clone()).unwrap();
            assert!(rotated.same_blocks(&decode(&encode(&rotated,5136).unwrap(),false).unwrap()));
        }}
    }
    #[test]
    fn broken_grids_cannot_expand_or_shift_the_merged_plan(){
        let mut parts=Fields::new();
        for (i,(x,key,value)) in [
            (i32::MIN,"BlockStates",Tag::Longs(vec![])),
            (i32::MAX,"BlockStates",Tag::Longs(vec![0,0])),
            (-45,"BlockStatePalette",Tag::List(vec![])),
            (100,"BlockStatePalette",Tag::Num(1)),
            (40_000_000,"BlockStatePalette",Tag::List(vec![Tag::Map(Fields::new())])),
        ].into_iter().enumerate(){
            let mut invalid=lite_part([x,0,0],[1;3],&["stone"],&[0]);
            invalid.insert(key.into(),value);
            parts.insert(format!("bad{i}"),Tag::Map(invalid));
        }
        let mut missing=lite_part([-10,0,0],[1;3],&["stone"],&[0]);
        missing.remove("BlockStates");
        parts.insert("missing".into(),Tag::Map(missing));
        parts.insert("zero".into(),Tag::Map(lite_part([i32::MIN,0,0],[1,0,1],&["stone"],&[0])));
        let mut root=Fields::from([("Regions".into(),Tag::Map(parts))]);
        assert!(litematic(&root).is_err());
        let Some(Tag::Map(parts))=root.get_mut("Regions") else {panic!()};
        parts.insert("left".into(),Tag::Map(lite_part([5,0,0],[-2,1,1],&["glass"],&[0,0])));
        parts.insert("right".into(),Tag::Map(lite_part([7,0,0],[1;3],&["stone"],&[0])));
        let clip=litematic(&root).unwrap();
        assert_eq!(clip.skipped_regions,7);
        assert_eq!(clip.span,[4,1,1]);
        assert_eq!(clip.data,[1,1,0,2]);
        assert_eq!(clip.palette,["minecraft:glass","minecraft:stone"]);
        assert!(clip.same_blocks(&decode(&encode(&clip,5023).unwrap(),false).unwrap()));
    }

    #[test]
    fn air_skipped_cells_and_uncovered_gaps_never_request_world_edits(){
        // Explicit air, a missing palette index, an unresolved state and a gap
        // all become 0 today. We must not infer a request to clear any of them.
        let a=lite_part([0;3],[4,1,1],&["stone","air","future_block"],&[0,1,3,2]);
        let b=lite_part([5,0,0],[1;3],&["glass"],&[0]);
        let root=Fields::from([("Regions".into(),Tag::Map(Fields::from([
            ("A".into(),Tag::Map(a)),("B".into(),Tag::Map(b))
        ])))]);
        let clip=lite_resolved(&root,&mut |clip,_|clip.resolve_import(|name|
            (!name.contains("future_block")).then(||(name.to_owned(),false)))).unwrap();
        assert_eq!(clip.data,[1,0,0,0,0,2]);
        assert_eq!(clip.unresolved.keys().copied().collect::<Vec<_>>(),[3]);
        assert_eq!(clip.skipped_blocks,2);
        let pose=crate::scene::Pose::new([0;3],0,false).unwrap();
        assert_eq!(clip.cells(pose).map(|(p,_)|p).collect::<Vec<_>>(),[[0,0,0],[5,0,0]]);
        let mut g=crate::survival::Guide::new(std::sync::Arc::new(clip),[0;3],(0,1)).unwrap();
        g.scan(|pos,_|{
            assert!(matches!(pos[0],0|5));
            crate::survival::Mark::Done
        });
        assert_eq!((g.total.done,g.total.total,g.total.wrong),(2,2,0));
    }
    #[test]
    fn oversized_lite_regions_are_not_silently_discarded(){
        for size in [[33_554_433,1,1],[i32::MIN,1,1],[60_000_000,60_000_000,60_000_000]] {
            let large=lite_part([0;3],size,&["stone"],&[0]);
            let small=lite_part([0;3],[1;3],&["glass"],&[0]);
            let root=Fields::from([("Regions".into(),Tag::Map(Fields::from([
                ("A".into(),Tag::Map(small)),("B".into(),Tag::Map(large))
            ])))]);
            assert_eq!(lite_resolved(&root,&mut |_,_|panic!("must stop before resolving states")),Err(REGION_LIMIT));
        }
        assert!(crate::lang::Language::English.diagnostic(REGION_LIMIT.into()).contains("64 MiB"));
        assert!(crate::lang::Language::English.diagnostic(REGION_BOUNDS.into()).contains("too far apart"));
    }
    #[test]
    fn multiple_lite_regions_first_solid_wins_and_separated_regions_are_bounded(){
        let a=lite_part([0,0,0],[2,1,1],&["stone"],&[0,0]);
        let b=lite_part([1,0,0],[1,1,1],&["gold_block"],&[0]);
        let root=Fields::from([("Regions".into(),Tag::Map(Fields::from([
            ("A".into(),Tag::Map(a)),("B".into(),Tag::Map(b))
        ])))]);
        let clip=litematic(&root).unwrap();
        assert_eq!((clip.count,clip.ignored),(2,1));
        assert_eq!(clip.palette,["minecraft:stone"]);
        let a=lite_part([0,0,0],[1;3],&["stone"],&[0]);
        let b=lite_part([40_000_000,0,0],[1;3],&["gold_block"],&[0]);
        let far=Fields::from([("Regions".into(),Tag::Map(Fields::from([
            ("A".into(),Tag::Map(a)),("B".into(),Tag::Map(b))
        ])))]);
        assert_eq!(litematic(&far),Err(REGION_BOUNDS));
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
        let a=Actor{kind:"minecraft:armor_stand".into(),pos:[0.5,0.,1.25],rot:[20.,0.],flags:3,dye:None,pose:Some([[1.,2.,3.];6]),detail:None};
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
    #[test]
    fn beehive_tile_matches_both_blocks_but_keeps_no_world_links() {
        for block in ["minecraft:bee_nest[facing=north,honey_level=3]","minecraft:beehive"] {
            assert_eq!(default_kind(block),Some("minecraft:beehive"));
            let mut tile=Fields::new();
            tile.insert("bees".into(),Tag::List(vec![]));
            assert_eq!(inventory(&tile,block).unwrap(),(None,0));
            tile.insert("flower_pos".into(),Tag::Ints(vec![12,67,45]));
            assert_eq!(inventory(&tile,block).unwrap(),(None,1));
            let clip=Blueprint::new([1,1,1],vec![block.into()],vec![1]).unwrap();
            assert!(clip.same_blocks(&decode(&encode(&clip,4671).unwrap(),false).unwrap()));
        }
    }
    #[test]
    fn idle_timers_are_defaults_only_for_their_own_blocks() {
        let mut brewing=Fields::from([("Fuel".into(),Tag::Num(0)),("BrewTime".into(),Tag::Num(0))]);
        assert_eq!(inventory(&brewing,"minecraft:brewing_stand").unwrap(),(None,0));
        assert_eq!(inventory(&brewing,"minecraft:chest").unwrap(),(None,1));
        brewing.insert("Fuel".into(),Tag::Num(1));
        assert_eq!(inventory(&brewing,"minecraft:brewing_stand").unwrap(),(None,1));
        let mut furnace=Fields::from([
            ("lit_total_time".into(),Tag::Num(1600)),("lit_time_remaining".into(),Tag::Num(0)),
            ("cooking_time_spent".into(),Tag::Num(0)),("cooking_total_time".into(),Tag::Num(200)),
            ("Items".into(),Tag::List(vec![])),
        ]);
        assert_eq!(inventory(&furnace,"minecraft:furnace").unwrap(),(None,0));
        furnace.insert("lit_time_remaining".into(),Tag::Num(1));
        assert_eq!(inventory(&furnace,"minecraft:furnace").unwrap(),(None,1));
    }

    #[test]
    fn house_report_separates_inventory_and_decoration_from_block_loss() {
        let mut data=vec![1;15];
        data.extend([2,2,2,2,3]);
        let mut clip=Blueprint::new([20,1,1],vec!["minecraft:chest".into(),
            "minecraft:decorated_pot".into(),"minecraft:chiseled_bookshelf[slot_1_occupied=true]".into()],data).unwrap();
        let mut tiles=Vec::new();
        for i in 0..20 {
            let id=if i<15 {"minecraft:chest"}else if i<19 {"minecraft:decorated_pot"}else{"minecraft:chiseled_bookshelf"};
            let mut t=Fields::from([("id".into(),Tag::Text(id.into())),("Pos".into(),Tag::Ints(vec![i,0,0]))]);
            if i<15 {
                let items=(0..if i==0 {24}else{1}).map(|slot|{
                    let mut item=Fields::from([("Slot".into(),Tag::Num(slot)),("id".into(),Tag::Text("minecraft:shears".into()))]);
                    if slot>0 {
                        item.insert("components".into(),Tag::Map(Fields::from([("minecraft:damage".into(),Tag::Num(4))])));
                    }
                    Tag::Map(item)
                }).collect();
                t.insert("Items".into(),Tag::List(items));
            }else if i<19 {
                t.insert("sherds".into(),Tag::List((0..4).map(|_|Tag::Text("minecraft:guster_pottery_sherd".into())).collect()));
            }
            tiles.push(Tag::Map(t));
        }
        let m=Fields::from([("TileEntities".into(),Tag::List(tiles))]);
        check_tiles(&m,&mut clip,&mut HashSet::new()).unwrap();
        assert_eq!((clip.count,clip.skipped_blocks,clip.ignored,clip.cargo.len()),(20,0,28,15));
        assert_eq!(clip.notes,ImportNotes{slots:23,pots:4,shelves:1,ticks:0});
        assert!(matches!(&clip.cargo[&0],Cargo::Items(v) if v.len()==1 && v[0].slot==0));
        assert!(clip.palette[2].contains("_occupied=true"));
        let desc=clip.cargo_notice(crate::lang::Language::Spanish);
        assert!(desc.contains("23 ranuras") && desc.contains("4 vasijas") && desc.contains("1 librería"));
        assert!(!desc.contains("bloques omitidos"));
        let rotated=clip.oriented(crate::scene::Pose::new([0;3],1,false).unwrap(),clip.palette.clone()).unwrap();
        assert_eq!(rotated.notes,clip.notes);
    }

    #[test]
    fn medieval_decorations_keep_blocks_and_omit_only_nonportable_data(){
        let mut c=Blueprint::new([5,1,1],
            ["minecraft:campfire[lit=false]","minecraft:soul_campfire","minecraft:decorated_pot",
             "minecraft:trapped_chest","custom:ornament"].map(str::to_owned).to_vec(),vec![1,2,3,4,5]).unwrap();
        let mut tiles=Vec::new();
        for (i,kind) in ["minecraft:campfire","minecraft:campfire","minecraft:decorated_pot","minecraft:chest","custom:ornament"].iter().enumerate(){
            let mut tile=Fields::from([("id".into(),Tag::Text((*kind).into())),("Pos".into(),Tag::Ints(vec![i as i32,0,0]))]);
            if i<2 {
                tile.insert("CookingTimes".into(),Tag::Ints(vec![0;4]));
                tile.insert("CookingTotalTimes".into(),Tag::Ints(vec![0;4]));
                tile.insert("Items".into(),Tag::List(vec![]));
            }
            if i==2 {
                tile.insert("sherds".into(),Tag::Map(["back","left","front","right"].into_iter().map(|k|
                    (k.into(),Tag::Map(Fields::from([("id".into(),Tag::Text("minecraft:brick".into()))])))).collect()));
            }
            if i==4 {tile.insert("unknown".into(),Tag::Text("opaque".into()));}
            tiles.push(Tag::Map(tile));
        }
        let fields=Fields::from([("TileEntities".into(),Tag::List(tiles))]);
        check_tiles(&fields,&mut c,&mut HashSet::new()).unwrap();
        assert_eq!(c.ignored,1);
        assert_eq!(c.count,5);
        assert!(c.cargo.is_empty());
        let restored=decode(&encode(&c,5023).unwrap(),false).unwrap();
        assert!(c.same_blocks(&restored));
        let data=Fields::from([("CookingTimes".into(),Tag::Ints(vec![1,0,0,0]))]);
        assert_eq!(inventory(&data,"minecraft:campfire").unwrap(),(None,1));
        let patterned=Fields::from([("sherds".into(),Tag::List(vec![Tag::Text("minecraft:angler_pottery_sherd".into())]))]);
        assert_eq!(inventory(&patterned,"minecraft:decorated_pot").unwrap(),(None,1));
    }

    #[test]
    fn decorative_entities_and_empty_jukebox_roundtrip(){
        use crate::scene::Pose;
        let mut painting=Fields::from([
            ("block_pos".into(),Tag::Ints(vec![2,-3,1])),
            ("facing".into(),Tag::Num(3)),("variant".into(),Tag::Text("minecraft:stage".into()))]);
        let d=decoration("minecraft:painting",&painting,[0.,4.,0.]).unwrap();
        assert_eq!(d,Decoration::Painting{anchor:[2,1,1],facing:3,variant:"minecraft:stage".into()});
        painting.insert("variant".into(),Tag::Text("other:bad".into()));
        let a=Actor{kind:"minecraft:painting".into(),pos:[2.03125,1.5,1.5],rot:[270.,0.],flags:0,dye:None,pose:None,detail:Some(d)};
        let bad=Actor{detail:decoration("minecraft:painting",&painting,[0.,4.,0.]),..a.clone()};
        assert!(!bad.valid([5,5,4]));
        let f=Actor{kind:"minecraft:item_frame".into(),pos:[1.5,1.03125,2.5],rot:[0.,-90.],flags:0,dye:None,pose:None,
            detail:Some(Decoration::Frame{anchor:[1,1,2],facing:1,rotation:4,item:Some("minecraft:feather".into())})};
        let m=Actor{kind:"minecraft:hopper_minecart".into(),pos:[3.5,2.,1.5],rot:[0.;2],flags:0,dye:None,pose:None,
            detail:Some(Decoration::Minecart{name:Some("Fuel".into()),items:vec![]})};
        let occupied=Fields::from([("Items".into(),Tag::List(vec![Tag::Map(Fields::new())]))]);
        assert!(decoration("minecraft:hopper_minecart",&occupied,[0.;3]).is_none());
        let mut grid=vec![0;5*5*4];grid[0]=1;
        let c=Blueprint::build([5,5,4],vec!["minecraft:jukebox[has_record=false]".into()],grid,vec![a,f,m],0).unwrap();
        assert_eq!(default_kind(&c.palette[0]),Some("minecraft:jukebox"));
        for turn in 0..4 {for mirror in [false,true]{
            let p=Pose::new([0;3],turn,mirror).unwrap().with_span(c.span);
            let v=c.oriented(p,c.palette.clone()).unwrap();
            assert_eq!(v.actors[0].anchor(),Some(p.remap([2,1,1])));
            assert_eq!(v.actors[1].anchor(),Some(p.remap([1,1,2])));
            let Some(Decoration::Painting{facing,..})=v.actors[0].detail.as_ref() else{panic!()};
            assert_eq!(*facing,((if mirror{1}else{3})+turn as u8)%4);
            assert!(v.same_blocks(&Blueprint::unpack(&v.pack()).unwrap()));
            assert!(v.same_blocks(&decode(&encode(&v,5023).unwrap(),false).unwrap()));
        }}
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
    fn structure_fix_bookshelf_is_an_empty_oriented_block_not_a_generic_inventory() {
        let empty="minecraft:chiseled_bookshelf[facing=west,slot_0_occupied=false,slot_5_occupied=false]";
        assert_eq!(default_kind(empty),Some("minecraft:chiseled_bookshelf"));
        assert_eq!(default_kind("minecraft:chiseled_bookshelf[slot_5_occupied=true]"),None);
        assert_eq!(crate::blueprint::slots(empty),0);
        assert_eq!(default_kind("other:chiseled_bookshelf"),None);
        assert_eq!(default_kind("minecraft:command_block"),None);
        assert_eq!(default_kind("minecraft:lectern[has_book=true]"),None);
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
        assert!(Actor::supported("minecraft:chest_minecart"));
        assert!(default_kind("other:chest").is_none());
        assert!(default_kind("minecraft:lectern[has_book=true]").is_none());
    }
    #[test]
    fn items_tick_events_and_mismatched_tiles_are_never_silently_dropped() {
        assert_eq!(decode(&furnished_lite(true,false),true).unwrap().ignored,1);
        assert_eq!(decode(&furnished_lite(false,true),true).unwrap().ignored,1);
        let mut wrong=furnished_lite(false,false);
        let p=wrong.windows(15).rposition(|s|s==b"minecraft:chest").unwrap();
        wrong[p..p+15].copy_from_slice(b"minecraft:shelf");
        assert_eq!(decode(&wrong,true).unwrap().ignored,1);
        let mut out=furnished_lite(false,false);
        let x=out.windows(4).rposition(|s|s==[3,0,1,b'x']).unwrap()+4;
        for invalid in [-1i32,6,0] {
            out[x..x+4].copy_from_slice(&invalid.to_be_bytes());
            assert_eq!(decode(&out,true).unwrap().ignored,1);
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
            rot:[0.,0.],flags:0,dye:Some(15),pose:None,detail:None};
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
