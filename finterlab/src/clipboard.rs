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

const DIRECTIONS:[&str;6]=["east","up","south","west","down","north"];
fn direction(value:&str)->Option<i8>{
    let i=DIRECTIONS.iter().position(|&s|s==value)?;
    Some((i%3+1) as i8*if i<3 {1}else{-1})
}
fn label(d:i8)->&'static str {DIRECTIONS[d.unsigned_abs() as usize-1+if d<0 {3}else{0}]}
fn incompatible(name:&str)->String {format!("Giro incompatible. Vuelve a girar antes de colocar. · {name}")}

// Transform signed directions with exactly the same basis as Pose::remap.
// A trapdoor's two planes are its closed half and its open side (opposite
// facing). Exchanging them also exchanges open/closed, preserving the hinge.
fn tilted(name:&str,p:Pose)->Result<String,String> {
    let Some((block,_))=name.split_once('[') else {return Ok(name.to_owned())};
    tilt_properties(name,block,p).ok_or_else(||incompatible(name))
}
fn tilt_properties(name:&str,block:&str,p:Pose)->Option<String>{
    let prop=|k|crate::survival::prop(name,k);
    let rows=crate::scene::basis(p.turn,p.mirrored);
    let map=|d:i8|{
        let i=p.mapped_axis(d.unsigned_abs() as usize-1);
        (i as i8+1)*rows[i].signum()*d.signum()
    };
    let inverted=map(2)==-2;
    let reverse=inverted!=p.mirrored;
    let trap=block.ends_with("_trapdoor");
    let stair=block.ends_with("_stairs");
    let door=block.ends_with("_door");
    let sides=block.ends_with("_wall") || block.ends_with("_fence") ||
        block.ends_with("_pane") || block=="minecraft:iron_bars";
    let mut facing=prop("facing").and_then(direction).map(map);
    let mut half=prop("half");
    let mut open=prop("open");
    if trap || stair {
        let mut vertical=map(match half? {"top"=>2,"bottom"=>-2,_=>return None});
        let mut side=facing? * if trap {-1}else{1};
        if vertical.abs()!=2 {
            if side.abs()!=2 {return None;}
            if trap {
                if prop("powered")==Some("true"){return None;}
                open=Some(match open? {"true"=>"false","false"=>"true",_=>return None});
            }else if prop("shape")!=Some("straight"){return None;}
            std::mem::swap(&mut vertical,&mut side);
        }
        half=Some(if vertical>0 {"top"}else{"bottom"});
        facing=Some(if trap {-side}else{side});
    }else if door {
        if !inverted {return None;}
        half=Some(match half? {"lower"=>"upper","upper"=>"lower",_=>return None});
    }
    let mut pairs=Vec::new();
    for pair in name.split_once('[')?.1.strip_suffix(']')?.split(',') {
        let (key,value)=pair.split_once('=')?;
        let next=match key {
            "axis"=>["x","y","z"][p.mapped_axis(["x","y","z"].iter().position(|&a|a==value)?)],
            "facing" if trap || stair || door || matches!(block,"minecraft:dispenser"|"minecraft:dropper"|
                "minecraft:piston"|"minecraft:sticky_piston"|"minecraft:observer"|"minecraft:end_rod"|
                "minecraft:lightning_rod"|"minecraft:barrel")=>label(facing?),
            "half" if door || trap || stair=>half?,
            "open" if door || trap || block=="minecraft:barrel"=>open?,
            "extended" if value=="false"=>value,
            "type" if block.ends_with("_slab")=>match value {
                "double"=>value,"bottom" if inverted=>"top","top" if inverted=>"bottom",_=>return None,
            },
            "shape" if stair=>match (reverse,value) {
                (true,"inner_left")=>"inner_right",(true,"inner_right")=>"inner_left",
                (true,"outer_left")=>"outer_right",(true,"outer_right")=>"outer_left",_=>value,
            },
            "hinge" if door && reverse=>if value=="left" {"right"}else{"left"},
            "hinge" if door=>value,
            "north"|"east"|"south"|"west" if sides && inverted=>{
                let world=direction(key)?;
                let src=rows[world.unsigned_abs() as usize-1]*world.signum();
                let side=prop(label(src))?;
                if side=="low" {return None;}
                side
            }
            "up" if inverted && block.ends_with("_wall")=>value,
            "waterlogged"|"persistent"|"distance"|"snowy"|"lit"|"powered"|"level"=>value,
            _=>return None,
        };
        pairs.push(format!("{key}={next}"));
    }
    Some(format!("{block}[{}]",pairs.join(",")))
}

// The six occupancy bits describe actual books. Our portable format never
// imports this inventory, so only place the corresponding empty shelf.
fn empty_bookshelf(name:&str)->Option<String>{
    (name.starts_with("minecraft:chiseled_bookshelf[") && name.contains("_occupied=true"))
        .then(||name.replace("_occupied=true","_occupied=false"))
}

// Resolve once per palette entry. None excludes that entry, never substitutes
// air. Keep the original palette and indices intact for preview and export.
pub fn resolve(host:&dyn Host,clip:&Blueprint,p:Pose)->Result<Vec<Option<(BlockState,bool)>>,String> {
    let facts=host.block_states();
    let allowed=|mut state:BlockState|{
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
        Some((state,emptied))
    };
    clip.palette.iter().map(|name|{
        let Some(original)=host.block_state_id(name) else {
            return if p.turn!=0 || p.mirrored {Err(incompatible(name))}else{Ok(None)};
        };
        // Fail the entire palette before creating a task. Content exclusions
        // still follow the independent block-entity allow-list.
        transform(host,original,p).map(allowed)
    }).collect()
}

// Registered states can be inspected and exported even if their block
// entity type is not on the creative placement allow-list.
pub fn resolve_preview(host:&dyn Host,clip:&Blueprint,p:Pose)->Result<Vec<BlockState>,String> {
    if !clip.actors.is_empty(){blueprint::Actor::check_pose(p)?;}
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
    let original=state;
    let invalid=||incompatible(&host.block_state_string(original).unwrap_or_default());
    if p.turn>=4 {
        let canonical=host.block_state_string(state).ok_or("No se pudo leer el estado.")?;
        let target=tilted(&canonical,p)?;
        state=host.block_state_id(&target).ok_or_else(invalid)?;
        if host.block_state_string(state).as_deref()!=Some(&target){return Err(invalid());}
    } else {
        if p.mirrored {
            state=facts.mirrored(state,p.min,StructureMirror::FrontBack).ok_or_else(invalid)?;
        }
        let rot=match p.turn {
            1=>Some(StructureRotation::Clockwise90),
            2=>Some(StructureRotation::Clockwise180),
            3=>Some(StructureRotation::Counterclockwise90),
            _=>None,
        };
        if let Some(rot)=rot {state=facts.rotated(state,p.min,rot).ok_or_else(invalid)?;}
    }
    if state!=original && (state.block()!=original.block() || facts.is_air(state)!=Some(false)){return Err(invalid());}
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
    dedup.notes=result.notes;
    dedup.skipped_blocks=result.skipped_blocks;
    dedup.skipped_regions=result.skipped_regions;
    dedup.adjusted_states=result.adjusted_states;
    dedup.first_unknown=result.first_unknown;
    dedup.unresolved=result.unresolved;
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
    fn spruce_trapdoor_rings_inversion(){
        let name="minecraft:spruce_trapdoor[facing=north,half=bottom,open=false,powered=false,waterlogged=false]";
        let p=Pose::new([0;3],0,false).unwrap().rotated(0,2);
        assert_eq!(tilted(name,p).unwrap(),name.replace("north","south").replace("bottom","top"));
    }
    #[test]
    fn rings_pin_the_same_trapdoor_planes_in_world_space(){
        use crate::{scene::{Scene,Ray,minus,shift},gizmo,survival::Guide};
        for (axis,dir) in [(0,"north"),(2,"west")] {
            let source=format!("minecraft:spruce_trapdoor[facing={dir},half=bottom,open=false,powered=false,waterlogged=false]");
            let c=Blueprint::new([2,1,3],vec![source.clone()],vec![0,1,0,0,0,0]).unwrap();
            let base=Pose::new([-12,42,19],0,false).unwrap().with_span(c.span);
            let mut s=Scene::from_pose(base);
            for step in 1..=4 {
                let eye=shift(s.pivot(),axis,8.);
                let aim=gizmo::point(s.pivot(),axis,0.4,gizmo::RADIUS);
                s.track_rings(Ray::new(eye,minus(aim,eye)).unwrap(),Some(axis));
                assert!(s.press() && s.finish());
                let pose=s.pose().unwrap();
                assert_eq!(pose,base.rotated(axis,step));
                if step==4 {assert_eq!(pose,base);continue;}
                let state=tilted(&source,pose).unwrap();
                assert_eq!(state.contains("open=true"),step%2==1);
                assert_eq!(tilted(&state,base.rotated(axis,4-step)).unwrap(),source);
                let plan=c.oriented(pose,vec![state.clone()]).unwrap();
                let mut guide=Guide::new(plan.into(),pose.min,(-64,384)).unwrap();
                guide.scan(|world,expected|{
                    assert_eq!(world,pose.remap([1,0,0]));
                    assert_eq!(expected,state);
                    crate::survival::Mark::Done
                });
                assert_eq!(guide.total.done,1);
            }
            let error=tilted(&source,base.rotated(2-axis,1)).unwrap_err();
            assert!(error.contains(&source));
        }
    }
    #[test]
    fn creative_tilt_preflight_then_verified_undo_redo(){
        use crate::placement::{World,Bounds,Task,History};
        use crate::scene::{Operation,Scene,Mode};
        struct Simulation<'a>(std::collections::BTreeMap<Pos,&'a str>);
        impl<'a> World<&'a str> for Simulation<'a>{
            fn read(&self,p:Pos)->Option<&'a str>{Some(self.0.get(&p).copied().unwrap_or("minecraft:air"))}
            fn set(&mut self,p:Pos,s:&'a str)->bool{
                if self.air(s){self.0.remove(&p);}else{self.0.insert(p,s);}
                true
            }
            fn air(&self,s:&str)->bool{s=="minecraft:air"}
        }
        let name="minecraft:spruce_trapdoor[facing=north,half=bottom,open=false,powered=false,waterlogged=false]";
        let clip=Blueprint::new([2,1,1],vec!["minecraft:oak_log[axis=y]".into(),name.into()],vec![1,2]).unwrap();
        let pose=Pose::new([11,65,-15],0,false).unwrap().with_span(clip.span);
        let mut world=Simulation(Default::default());
        let resolve=|p|clip.palette.iter().map(|s|tilted(s,p)).collect::<Result<Vec<_>,_>>();
        assert!(resolve(pose.rotated(2,1)).unwrap_err().contains(name));
        assert!(world.0.is_empty());
        let p=pose.rotated(0,1);
        let states=resolve(p).unwrap();
        let mut st=crate::State{clip:Some(clip.clone().into()),scene:Some(Scene::from_pose(p)),
            mode:Some(Mode::Rings(Some(0))),..Default::default()};
        st.report.frames=1;
        st.report.copies=clip.count;
        assert!(st.shortcut(crate::shortcuts::Shortcut::Place));
        let submitted=st.prepare(Operation::Place).unwrap().0.unwrap();
        assert_eq!(submitted,p);
        let bounds=Bounds{player:[[-2.;3],[-1.;3]],border:[-64.,-64.,64.,64.],height:[0,300]};
        let mut h:History<&str,u8>=History::default();
        for op in [Operation::Check,Operation::Place,Operation::Undo,Operation::Redo] {
            let cells=if matches!(op,Operation::Check|Operation::Place){
                clip.cells(submitted).map(|(pos,i)|(pos,states[i].as_str())).collect()
            }else{vec![]};
            let mut task=Task::new(&h,op,1,cells,vec![]).unwrap();
            while task.step(&mut h,&mut world,bounds,4).unwrap().is_none(){}
            if matches!(op,Operation::Check|Operation::Undo){assert!(world.0.is_empty());}
            else {
                assert_eq!(world.0[&[11,65,-15]],"minecraft:oak_log[axis=z]");
                assert_eq!(world.0[&[12,65,-15]],"minecraft:spruce_trapdoor[facing=north,half=top,open=true,powered=false,waterlogged=false]");
            }
        }
    }
    #[test]
    fn tilted_parts_preserve_connections_and_reject_impossible_planes(){
        let p=Pose::new([0;3],0,false).unwrap();
        for axis in [0,2] {
            let flip=p.rotated(axis,2);
            for name in ["minecraft:oak_door[facing=north,half=upper,hinge=left,open=false,powered=false]",
                "minecraft:oak_door[facing=north,half=lower,hinge=left,open=false,powered=false]",
                "minecraft:stone_slab[type=top,waterlogged=false]",
                "minecraft:oak_stairs[facing=south,half=top,shape=outer_right]",
                "minecraft:oak_fence[east=false,north=true,south=false,west=true]",
                "minecraft:glass_pane[east=false,north=true,south=false,west=true]",
                "minecraft:cobblestone_wall[east=none,north=tall,south=none,up=true,west=tall]"] {
                let next=tilted(name,flip).unwrap();
                assert_ne!(next,name);
                assert_eq!(tilted(&next,flip).unwrap(),name);
                assert!(tilted(name,p.rotated(axis,1)).is_err());
            }
        }
        let x=p.rotated(0,1);
        assert_eq!(tilted("minecraft:observer[facing=up,powered=false]",x).unwrap(),"minecraft:observer[facing=north,powered=false]");
        assert_eq!(tilted("minecraft:oak_stairs[facing=north,half=bottom,shape=straight]",x).unwrap(),
                   "minecraft:oak_stairs[facing=south,half=bottom,shape=straight]");
    }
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
