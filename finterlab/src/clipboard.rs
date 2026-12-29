//! The clipboard stores portable state strings, never a session's numeric IDs.
use std::collections::HashMap;
use mod_api::{BlockState,ClientHost,ConfigPath,Host,HostBlockStates,StructureMirror,StructureRotation};
use crate::{blueprint::{self,Blueprint},format,scene::{Pos,Pose}};

fn allow_capture(host:&dyn Host,state:BlockState)->Result<(),String> {
    let facts=host.block_states();
    if facts.is_air(state)!=Some(false) {return Err("Estado desconocido o vacío.".into());}
    match facts.has_block_entity(state) {
        Some(false)=>Ok(()),
        // Client-side copies cannot establish that a server inventory is empty.
        Some(true)=>Err("La copia desde el mundo no incluye contenedores. Usa un plano sin objetos.".into()),
        None=>Err("El juego no reconoce el estado de este bloque.".into()),
    }
}

pub struct Capture {
    min:Pos,span:Pos,
    cache:HashMap<BlockState,u16>,
    palette:Vec<String>,
    data:Vec<u16>,
    actors:Vec<blueprint::Actor>,
    omitted:usize,
    hanging:Vec<u128>,
    scanned:bool,
    waiting:Option<(i64,usize,u8)>,
}
impl Capture {
    pub fn new(a:Pos,b:Pos)->Result<Self,String>{
        let (min,span)=blueprint::corners(a,b)?;
        if blueprint::volume(span)?>blueprint::MAX_PLAN/size_of::<blueprint::Cell>() {
            return Err("La selección supera los 64 MiB de celdas. Divídela en partes.".into());
        }
        Ok(Self{min,span,cache:HashMap::new(),palette:vec![],data:vec![],
            actors:vec![],omitted:0,hanging:vec![],scanned:false,waiting:None})
    }
    pub fn receive(&mut self,serial:i64,mut data:&[u8]){
        let Some((request,n,_))=self.waiting else{return};
        if request!=serial{return;}
        self.waiting=None;
        let Ok(actors)=Blueprint::unpack_actors(&mut data,n) else {self.omitted+=n;return};
        if !data.is_empty() {self.omitted+=n;return;}
        let before=self.actors.len();
        self.actors.extend(actors.into_iter().filter(|a|a.anchor().is_some() && a.valid(self.span)));
        self.omitted+=n-(self.actors.len()-before);
    }
    pub fn step(&mut self,host:&mut dyn ClientHost)->Result<Option<Blueprint>,String>{
        let level=host.client_session().client_level().ok_or("Entra en un mundo local.")?;
        if self.scanned {
            if let Some((_,n,ticks))=&mut self.waiting {
                if *ticks>0 {*ticks-=1;return Ok(None);}
                self.omitted+=*n+self.hanging.len();
                self.waiting=None;
                self.hanging.clear();
            }
            if !self.hanging.is_empty() {
                let start=self.hanging.len().saturating_sub(crate::bridge::HANGING_BATCH);
                let batch=&self.hanging[start..];
                match crate::bridge::request_hanging(host,self.min,batch) {
                    Ok(serial)=>self.waiting=Some((serial,batch.len(),100)),
                    Err(_)=>{self.omitted+=self.hanging.len();self.hanging.clear();return Ok(None);}
                }
                self.hanging.truncate(start);
                return Ok(None);
            }
            return Ok(Some(Blueprint::build(self.span,std::mem::take(&mut self.palette),
                std::mem::take(&mut self.data),std::mem::take(&mut self.actors),self.omitted)?));
        }
        let Self{min,span,cache,palette,data,..}=self;
        let n=blueprint::volume(*span)?;
        let end=(data.len()+4096).min(n);
        data.try_reserve(end-data.len()).map_err(|_|blueprint::LIMIT)?;
        for i in data.len()..end {
            let rel=blueprint::local(*span,i);
            let pos=std::array::from_fn(|j|min[j]+rel[j]);
            if (i%4096==0 || (rel[0]==0 || pos[0].rem_euclid(16)==0) &&
               (rel[2]==0 || pos[2].rem_euclid(16)==0)) && !level.is_loaded(host,pos) {
                return Err(format!("Zona sin cargar · {pos:?}"));
            }
            let state=level.block_state(host,pos).ok_or_else(||format!("Zona sin cargar · {pos:?}"))?;
            let id=match cache.entry(state) {
                std::collections::hash_map::Entry::Occupied(e)=>*e.get(),
                std::collections::hash_map::Entry::Vacant(e)=>{
                    let name=host.block_state_string(state).ok_or("Estado desconocido.")?;
                    let index=if blueprint::air(&name){0}else{
                        allow_capture(host,state)?;
                        palette.push(name);
                        u16::try_from(palette.len()).map_err(|_|"Demasiados materiales diferentes.")?
                    };
                    *e.insert(index)
                }
            };
            data.push(id);
        }
        if data.len()<n{return Ok(None);}
        let low=min.map(f64::from);
        let high=std::array::from_fn(|i|low[i]+span[i] as f64);
        let creative=crate::guide::mode(host)==Some(mod_api::GameMode::Creative);
        for e in level.entities_in(host,low,high).ok_or("No se pudieron comprobar las entidades.")? {
            let Some(world)=e.position(host) else {continue};
            if !(0..3).all(|i|(low[i]..high[i]).contains(&world[i])) {continue;}
            let Some(kind)=e.kind(host).map(|k|k.id(host)) else {continue};
            if kind=="minecraft:player" {continue;}
            if self.actors.len()+self.hanging.len()>=blueprint::MAX_RECORDS {self.omitted+=1;continue;}
            if creative && matches!(kind.as_str(),"minecraft:painting"|"minecraft:item_frame"|"minecraft:glow_item_frame") {
                if let Some(id)=e.known_uuid(host){self.hanging.push(id);}else{self.omitted+=1;}
                continue;
            }
            if kind=="minecraft:cushion" || blueprint::Actor::needs_detail(&kind) || !blueprint::Actor::supported(&kind){self.omitted+=1;continue;}
            let mut flags=0;
            if let Some(f)=e.armor_stand_flags(host) {
                flags=u8::from(f.small)|(u8::from(f.show_arms)<<1)|(u8::from(!f.show_base_plate)<<2)|(u8::from(f.marker)<<3);
            }
            if e.no_gravity(host)==Some(true){flags|=16;}
            if e.is_invisible(host)==Some(true){flags|=32;}
            if e.is_silent(host)==Some(true){flags|=128;}
            let pose=e.armor_stand_pose(host).map(|p|[p.head,p.body,p.left_arm,p.right_arm,p.left_leg,p.right_leg]);
            let pos=std::array::from_fn(|i|world[i]-low[i]);
            let a=blueprint::Actor{kind,pos,dye:None,rot:e.rotation(host).unwrap_or_default(),flags,pose,detail:None};
            if a.valid(*span){self.actors.push(a);}else{self.omitted+=1;}
        }
        self.scanned=true;
        Ok(None)
    }
}

// A tilt can turn a vertical log sideways, but a sideways door has no valid state.
fn tilted(name:&str,p:Pose)->Result<String,String> {
    let Some((block,props))=name.split_once('[') else {return Ok(name.to_owned())};
    let mut pairs=Vec::new();
    for pair in props.trim_end_matches(']').split(',') {
        let (key,value)=pair.split_once('=').ok_or("Propiedad de bloque incorrecta.")?;
        match key {
            "axis"=>{
                let axis=["x","y","z"].iter().position(|&a|a==value).ok_or("Eje desconocido.")?;
                pairs.push(format!("axis={}",["x","y","z"][p.mapped_axis(axis)]));
            }
            "waterlogged"|"persistent"|"distance"|"snowy"|"lit"|"powered"|"level"=>pairs.push(pair.to_string()),
            _=>return Err(format!("Giro vertical incompatible. Usa /flab paste y gira en Y. · {block}")),
        }
    }
    Ok(format!("{block}[{}]",pairs.join(",")))
}

// The six occupancy bits describe actual books. Our portable format never
// imports this inventory, so only place the corresponding empty shelf.
fn empty_bookshelf(name:&str)->Option<String>{
    (name.starts_with("minecraft:chiseled_bookshelf[") && name.contains("_occupied=true"))
        .then(||name.replace("_occupied=true","_occupied=false"))
}

// Resolve once per palette entry. None excludes that entry, never substitutes
// air. Keep the original palette and indices intact for preview and export.
pub fn resolve(host:&dyn Host,clip:&Blueprint,p:Pose)->Vec<Option<(BlockState,bool)>> {
    let facts=host.block_states();
    clip.palette.iter().map(|name|{
        let mut state=host.block_state_id(name)?;
        if facts.is_air(state)? {return None;}
        let mut emptied=false;
        if facts.has_block_entity(state)? {
            let canonical=host.block_state_string(state)?;
            if let Some(empty)=empty_bookshelf(&canonical) {
                let safe=host.block_state_id(&empty)?;
                if safe.block()!=state.block() || host.block_state_string(safe)?!=empty {return None;}
                state=safe;
                emptied=true;
            }else{format::default_kind(&canonical)?;}
        }
        let target=transform(host,state,p).ok()?;
        if target!=state {
            if target.block()!=state.block() || facts.is_air(target)? {return None;}
            if facts.has_block_entity(target)? {format::default_kind(&host.block_state_string(target)?)?;}
        }
        Some((target,emptied))
    }).collect()
}

// Registered states can be inspected and exported even if their block
// entity type is not on the creative placement allow-list.
pub fn resolve_preview(host:&dyn Host,clip:&Blueprint,p:Pose)->Result<Vec<BlockState>,String> {
    let facts=host.block_states();
    clip.palette.iter().map(|name|{
        let state=host.block_state_id(name).ok_or_else(||format!("Bloque ausente o incompatible · {name}"))?;
        if facts.is_air(state)!=Some(false){return Err(format!("Estado desconocido o vacío · {name}"));}
        let target=transform(host,state,p)?;
        if target!=state && facts.is_air(target)!=Some(false){return Err(format!("Estado girado desconocido · {name}"));}
        Ok(target)
    }).collect()
}
fn transform(host:&dyn Host,mut state:BlockState,p:Pose)->Result<BlockState,String> {
    let facts=host.block_states();
    if p.turn>=4 {
        let canonical=host.block_state_string(state).ok_or("No se pudo leer el estado.")?;
        let target=tilted(&canonical,p)?;
        state=host.block_state_id(&target).ok_or("Este bloque no admite ese eje.")?;
    } else {
        if p.mirrored {
            state=facts.mirrored(state,p.min,StructureMirror::FrontBack).ok_or("No se pudo reflejar el bloque.")?;
        }
        let rot=match p.turn {
            1=>Some(StructureRotation::Clockwise90),
            2=>Some(StructureRotation::Clockwise180),
            3=>Some(StructureRotation::Counterclockwise90),
            _=>None,
        };
        if let Some(rot)=rot {state=facts.rotated(state,p.min,rot).ok_or("No se pudo girar el bloque.")?;}
    }
    Ok(state)
}

pub fn oriented(host:&dyn Host,clip:&Blueprint,p:Pose)->Result<Blueprint,String> {
    let names=resolve_preview(host,clip,p)?.into_iter().map(|s|host.block_state_string(s)
        .ok_or("No se pudo recuperar un estado.")).collect::<Result<Vec<_>,_>>()?;
    // Some imported palettes declare the same state both with and without defaults.
    let result=clip.oriented(p,names)?;
    let mut seen=std::collections::HashSet::new();
    if result.palette.iter().all(|s|seen.insert(s.as_str())) {return Ok(result);}
    let names=result.data.iter().map(|&i|Ok(if i==0 {"minecraft:air"} else {
        result.palette[usize::from(i)-1].as_str()
    }));
    let mut dedup=Blueprint::indexed(result.span,names,result.actors,result.omitted)?;
    dedup.cargo=result.cargo;
    dedup.ignored=result.ignored;
    dedup.skipped_blocks=result.skipped_blocks;
    dedup.skipped_regions=result.skipped_regions;
    dedup.adjusted_states=result.adjusted_states;
    dedup.first_unknown=result.first_unknown;
    Ok(dedup)
}

fn path(name:&str)->Result<ConfigPath,String> {ConfigPath::new(name).map_err(|e|e.to_string())}
pub fn slots(host:&dyn Host,lang:crate::lang::Language)->Result<String,String> {
    let files=host.data_files();
    let mut used=Vec::new();
    for n in 1..=9 {
        if files.stat(&path(&format!("slot-{n}.schem"))?).map_err(|e|e.to_string())?.is_some() {
            used.push(n.to_string());
        }
    }
    if used.is_empty(){Ok(lang.text("9 ranuras libres. Usa /flab save 1.","9 empty slots. Use /flab save 1.").into())}
    else {Ok(format!("{} · {} · /flab load <1-9>",lang.text("Ranuras ocupadas","Used slots"),used.join(", ")))}
}

pub fn save(host:&dyn Host,n:u8,overwrite:bool,clip:&Blueprint,p:Pose,lang:crate::lang::Language)->Result<String,String> {
    let dest=path(&format!("slot-{n}.schem"))?;
    let files=host.data_files();
    if !overwrite && files.stat(&dest).map_err(|e|e.to_string())?.is_some() {
        return Err(format!("{} {n} {} /flab overwrite {n}.",lang.text("Ranura","Slot"),
            lang.text("ocupada. Para reemplazarla usa","in use. To replace it use")));
    }
    write_schem(host,&dest,clip,p)?;
    Ok(format!("{} · slot-{n}.schem · {} {} · /flab load {n}",lang.text("Guardado","Saved"),clip.count,lang.text("bloques","blocks")))
}

pub fn write_schem(host:&dyn Host,dest:&ConfigPath,clip:&Blueprint,p:Pose)->Result<(),String> {
    let files=host.data_files();
    let oriented=oriented(host,clip,p)?;
    let bytes=format::encode(&oriented,host.server_data_version())?;
    if !oriented.same_blocks(&format::decode(&bytes,false)?) {return Err("Falló la verificación del plano.".into());}
    files.write(dest,&bytes).map_err(|e|e.to_string())
}

pub fn load(host:&dyn Host,n:u8,import:Option<bool>)->Result<Blueprint,String> {
    let name=match import {
        Some(true)=>format!("{n}.litematic"),Some(false)=>format!("{n}.schem"),None=>format!("slot-{n}.schem"),
    };
    read_plan(host,&name,import==Some(true))
}

pub fn read_plan(host:&dyn Host,name:&str,lite:bool)->Result<Blueprint,String> {
    let file=path(name)?;
    let files=host.data_files();
    let stat=files.stat(&file).map_err(|e|e.to_string())?
        .ok_or_else(||format!("Archivo ausente · horizon-mod-data/finterlab/{name}"))?;
    if stat.len>format::FILE_MAX as u64 {return Err("El archivo supera 16 MiB.".into());}
    let bytes=files.read(&file).map_err(|e|e.to_string())?;
    let current=host.server_data_version();
    let facts=host.block_states();
    Ok(format::decode_with(&bytes,lite,&mut |clip,version|clip.resolve_import(|name|{
        let exact=host.block_state_id(name);
        let mut adjusted=false;
        let state=if exact.is_some() && version.is_none_or(|v|v>=current) {exact?} else {
            let raw=state_nbt(name)?;
            let fixed=version.filter(|&v|v<current)
                .and_then(|v|host.data_fix(mod_api::DataKind::BlockState,raw.clone(),v,current).ok());
            let resolved=fixed.as_ref().and_then(|nbt|host.block_state_from_nbt(nbt))
                .or(exact).or_else(||host.block_state_from_nbt(&raw))?;
            adjusted=Some(resolved)!=exact;
            resolved
        };
        if facts.is_air(state)!=Some(false){return None;}
        Some((host.block_state_string(state)?,adjusted))
    }))?)
}

fn state_nbt(name:&str)->Option<mod_api::Compound>{
    use mod_api::{Compound,Tag};
    let (id,props)=name.split_once('[').map_or((name,None),|(id,p)|(id,Some(p)));
    if id.is_empty() || id.contains([']',',','=']) {return None;}
    let mut nbt=Compound::new();
    nbt.insert("Name".into(),Tag::String(id.into()));
    if let Some(props)=props {
        let mut fields=Compound::new();
        for pair in props.strip_suffix(']')?.split(',') {
            let (k,v)=pair.split_once('=')?;
            if k.is_empty() || v.is_empty() || k.contains(['[',']']) || v.contains(['[',']','='])
                || fields.insert(k.into(),Tag::String(v.into())).is_some(){return None;}
        }
        nbt.insert("Properties".into(),Tag::Compound(fields));
    }
    Some(nbt)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capture_bounds_replies_and_ignores_stale_or_duplicate_serials(){
        assert!(Capture::new([0;3],[4095,2,4095]).is_err());
        let mut c=Capture::new([0;3],[2;3]).unwrap();
        let frame=blueprint::Actor{kind:"minecraft:item_frame".into(),pos:[0.5;3],rot:[0.;2],
            flags:0,dye:None,pose:None,detail:Some(blueprint::Decoration::Frame{
                anchor:[0;3],facing:2,rotation:1,item:None})};
        let mut outside=frame.clone();
        outside.shift([4,0,0]);
        let mut data=Vec::new();
        Blueprint::pack_actors(&mut data,&[frame.clone(),outside]);
        c.waiting=Some((7,2,100));
        c.receive(6,&data);
        assert!(c.waiting.is_some());
        c.receive(7,&data);
        c.receive(7,&data);
        assert_eq!(c.actors,[frame]);
        assert_eq!(c.omitted,1);
        c.waiting=Some((8,1,100));
        c.receive(8,&data);
        c.waiting=Some((9,2,100));
        data.push(0);
        c.receive(9,&data);
        assert_eq!((c.actors.len(),c.omitted),(1,4));
    }
    #[test]
    fn structure_fix_clear_only_bookshelf_occupancy(){
        let full="minecraft:chiseled_bookshelf[facing=east,slot_0_occupied=true,slot_1_occupied=false,slot_5_occupied=true]";
        let safe=empty_bookshelf(full).unwrap();
        assert_eq!(safe,"minecraft:chiseled_bookshelf[facing=east,slot_0_occupied=false,slot_1_occupied=false,slot_5_occupied=false]");
        assert!(format::default_kind(&safe).is_some());
        assert_eq!(empty_bookshelf(&safe),None);
        assert_eq!(empty_bookshelf("other:chiseled_bookshelf[slot_0_occupied=true]"),None);
    }
    #[test]
    fn tilt_preserves_logs_and_refuses_unrepresentable_states() {
        let p=Pose::new([0;3],0,false).unwrap().rotated(0,1);
        assert_eq!(tilted("minecraft:oak_log[axis=y]",p).unwrap(),"minecraft:oak_log[axis=z]");
        assert!(tilted("minecraft:oak_stairs[facing=north,half=top]",p).is_err());
        assert_eq!(tilted("my_mod:tile",p).unwrap(),"my_mod:tile");
    }
}
