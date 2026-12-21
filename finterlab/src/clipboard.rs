//! The clipboard stores portable state strings, never a session's numeric IDs.
use std::collections::HashMap;
use mod_api::{BlockState,ClientHost,ConfigPath,Host,HostBlockStates,StructureMirror,StructureRotation};
use crate::{blueprint::{self,Blueprint},format,scene::{Pos,Pose}};

fn allowed(host:&dyn Host,state:BlockState)->Result<(),String> {
    let facts=host.block_states();
    if facts.is_air(state)!=Some(false) {return Err("Estado desconocido o vacío.".into());}
    if facts.has_block_entity(state)!=Some(false) {
        return Err("Hay un bloque con datos extra, como un cofre. Exclúyelo de la selección.".into());
    }
    Ok(())
}

pub fn capture(host:&dyn ClientHost,a:Pos,b:Pos)->Result<Blueprint,String> {
    let (min,span)=blueprint::corners(a,b)?;
    let level=host.client_session().client_level().ok_or("Entra en un mundo local.")?;
    let n=blueprint::volume(span)?;
    let mut cache=HashMap::new();
    let mut data=Vec::with_capacity(n);
    let mut palette=Vec::new();
    let mut solids=0;
    for i in 0..n {
        let rel=blueprint::local(span,i);
        let pos=std::array::from_fn(|j|min[j]+rel[j]);
        // Vanilla may report air for missing chunks. Probe each intersected
        // chunk at the lowest and highest layer before accepting such reads.
        if (rel[0]==0 || pos[0].rem_euclid(16)==0) && (rel[2]==0 || pos[2].rem_euclid(16)==0)
            && (rel[1]==0 || rel[1]==span[1]-1) && !level.is_loaded(host,pos) {
            return Err(format!("Zona sin cargar en {pos:?}."));
        }
        let state=level.block_state(host,pos).ok_or_else(||format!("Zona sin cargar en {pos:?}."))?;
        // Resolve each distinct local state once. The cuboid stores bytes,
        // including air, without allocating a string for every voxel.
        let id=match cache.entry(state) {
            std::collections::hash_map::Entry::Occupied(e)=>*e.get(),
            std::collections::hash_map::Entry::Vacant(e)=>{
                let name=host.block_state_string(state).ok_or("Estado desconocido.")?;
                let index=if blueprint::air(&name) {0} else {
                    if palette.len()==blueprint::STATES {return Err(blueprint::LIMIT.into());}
                    allowed(host,state)?;
                    palette.push(name);
                    palette.len() as u8
                };
                *e.insert(index)
            }
        };
        if id!=0 {solids+=1;}
        if solids>blueprint::SOLIDS {return Err(blueprint::LIMIT.into());}
        data.push(id);
    }
    Blueprint::new(span,palette,data).map_err(Into::into)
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
            _=>return Err(format!("Giro vertical incompatible con {block}. Usa /flab paste y gira en Y.")),
        }
    }
    Ok(format!("{block}[{}]",pairs.join(",")))
}

pub fn resolve(host:&dyn Host,clip:&Blueprint,p:Pose)->Result<Vec<BlockState>,String> {
    let facts=host.block_states();
    clip.palette.iter().map(|name|{
        let mut state=host.block_state_id(name).ok_or_else(||format!("Bloque ausente o incompatible · {name}"))?;
        allowed(host,state)?;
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
        if p.turn!=0 || p.mirrored {allowed(host,state)?;}
        Ok(state)
    }).collect()
}

pub fn oriented(host:&dyn Host,clip:&Blueprint,p:Pose)->Result<Blueprint,String> {
    let names=resolve(host,clip,p)?.into_iter().map(|s|host.block_state_string(s)
        .ok_or("No se pudo recuperar un estado.")).collect::<Result<Vec<_>,_>>()?;
    // Some imported palettes declare the same state both with and without defaults.
    let result=clip.oriented(p,names)?;
    let mut seen=std::collections::HashSet::new();
    if result.palette.iter().all(|s|seen.insert(s.as_str())) {return Ok(result);}
    let names=result.data.iter().map(|&i|if i==0 {"minecraft:air".into()} else {
        result.palette[usize::from(i)-1].clone()
    }).collect();
    Blueprint::from_names(result.span,names).map_err(Into::into)
}

fn path(name:&str)->Result<ConfigPath,String> {ConfigPath::new(name).map_err(|e|e.to_string())}
pub fn slots(host:&dyn Host)->Result<String,String> {
    let files=host.data_files();
    let mut used=Vec::new();
    for n in 1..=9 {
        if files.stat(&path(&format!("slot-{n}.schem"))?).map_err(|e|e.to_string())?.is_some() {
            used.push(n.to_string());
        }
    }
    if used.is_empty(){Ok("9 ranuras libres. Usa /flab save 1.".into())}
    else {Ok(format!("Ranuras ocupadas · {} · /flab load <1-9>",used.join(", ")))}
}

pub fn save(host:&dyn Host,n:u8,overwrite:bool,clip:&Blueprint,p:Pose)->Result<String,String> {
    let dest=path(&format!("slot-{n}.schem"))?;
    let files=host.data_files();
    if !overwrite && files.stat(&dest).map_err(|e|e.to_string())?.is_some() {
        return Err(format!("Ranura {n} ocupada. Para reemplazarla usa /flab overwrite {n}."));
    }
    write_schem(host,&dest,clip,p)?;
    Ok(format!("Guardado · slot-{n}.schem · {} bloques · /flab load {n}",clip.count))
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
        .ok_or_else(||format!("Falta horizon-mod-data/finterlab/{name}"))?;
    if stat.len>format::FILE_MAX as u64 {return Err("El archivo supera 128 KiB.".into());}
    let bytes=files.read(&file).map_err(|e|e.to_string())?;
    let clip=format::decode(&bytes,lite)?;
    oriented(host,&clip,Pose::new([0;3],0,false).unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tilt_preserves_logs_and_refuses_unrepresentable_states() {
        let p=Pose::new([0;3],0,false).unwrap().rotated(0,1);
        assert_eq!(tilted("minecraft:oak_log[axis=y]",p).unwrap(),"minecraft:oak_log[axis=z]");
        assert!(tilted("minecraft:oak_stairs[facing=north,half=top]",p).is_err());
        assert_eq!(tilted("my_mod:tile",p).unwrap(),"my_mod:tile");
    }
}
