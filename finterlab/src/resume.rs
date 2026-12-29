//! Client-side persistence for pinned survival guides. Creative placement and
//! history do not pass through this module.
use crate::{FinterLab,State,clipboard,guide,scene::{Mode,Scene},survival::{self,Guide},resume_data::{self,Snapshot,WorldKey}};
use mod_api::{ClientHost,GameMode,ConfigPath,ConfigEntryKind};
use std::sync::Arc;

#[derive(Default)]
pub struct Tracker {
    world:Option<WorldKey>,
    attempted:bool,
    active:Option<Snapshot>,
    // Retain the encoded bytes only while a guide is active so changing the
    // visible layer doesn't serialize/compress the whole clipboard again.
    encoded:Option<Vec<u8>>,
    blocked:bool,
}

fn world(host:&dyn ClientHost)->Option<WorldKey>{
    let session=host.client_session();
    let server=session.client_server()?;
    if !server.integrated_local || session.client_level().is_none(){return None;}
    WorldKey::new(server.save_folder.as_deref()?,host.dimension())
}
fn path(key:&WorldKey)->Result<ConfigPath,String> {ConfigPath::new(&key.path()).map_err(|e|e.to_string())}
fn notice(host:&mut dyn ClientHost,message:String) {let _=host.chat_line(crate::line(message));}
fn restored(lang:crate::lang::Language)->String {
    lang.text("Guía recuperada · Comprobando bloques del mundo.","Guide restored · Checking world blocks.").into()
}

fn read_checkpoint(kind:ConfigEntryKind,len:u64,read:impl FnOnce()->Result<Vec<u8>,String>)->Result<Vec<u8>,String>{
    if kind!=ConfigEntryKind::File || len==0 {return Err("Archivo de recuperación no válido.".into());}
    if len>resume_data::MAX as u64 {return Err("La guía guardada supera 64 MiB.".into());}
    let bytes=read()?;
    // The file can change between stat and read. Never trust a changed
    // payload for restore or the ownership check before deletion.
    if bytes.len() as u64!=len {return Err("La guía guardada cambió durante la lectura.".into());}
    Ok(bytes)
}

fn saved(host:&dyn ClientHost,key:&WorldKey)->Result<Option<Vec<u8>>,String>{
    let path=path(key)?;
    let fs=host.data_files();
    let Some(stat)=fs.stat(&path).map_err(|e|e.to_string())? else {return Ok(None)};
    let bytes=read_checkpoint(stat.kind,stat.len,||fs.read(&path).map_err(|e|e.to_string()))?;
    if resume_data::owner(&bytes)?!=*key {return Err("El archivo de guardado corresponde a otro mundo.".into());}
    Ok(Some(bytes))
}

impl State {
    fn checkpoint(&self)->Option<Snapshot>{
        let guide=self.guide.as_ref()?;
        let pose=self.scene.filter(|s|!s.dragging())?.pose()?;
        Some(Snapshot{name:if self.demo {"Arco de prueba".into()}else{self.clip_name.clone()},
            source:self.active().cloned(),pose,layer:guide.view.layer})
    }
}

impl FinterLab {
    fn restore_checkpoint(&self,host:&dyn ClientHost,key:&WorldKey,tracker:&mut Tracker)->Result<bool,String>{
        let Some(bytes)=saved(host,key)? else {return Ok(false)};
        let snapshot=resume_data::decode(key,&bytes)?;
        let height=host.client_session().client_level().and_then(|l|l.height(host))
            .ok_or("No se pudo leer la altura del mundo.")?;
        let oriented=if let Some(c)=&snapshot.source {clipboard::oriented(host,c,snapshot.pose)?}
            else {survival::arch(snapshot.pose)?};
        let mut guide=Guide::new(Arc::new(oriented),snapshot.pose.min,height)?;
        guide.restore_layer(snapshot.layer);
        let mut st=self.state();
        // Only a visual guide is restored; all world observations start Unknown.
        st.clear();
        st.survival=true;
        st.clip=snapshot.source.clone();
        st.clip_name=snapshot.name.clone();
        st.demo=snapshot.source.is_none();
        st.scene=Some(Scene::from_pose(snapshot.pose));
        st.mode=Some(Mode::Ghost);
        st.guide=Some(guide);
        tracker.active=Some(snapshot);
        tracker.encoded=Some(bytes);
        Ok(true)
    }

    pub fn reset_resume(&self){
        *self.resume.lock().unwrap_or_else(|e|e.into_inner())=Tracker::default();
    }

    pub fn resume_command(&self,host:&dyn ClientHost)->Result<String,String>{
        let lang=self.state().lang;
        if guide::mode(host)!=Some(GameMode::Survival){return Err(lang.text("La guía guardada se recupera en supervivencia.","Resume saved guides in survival.").into());}
        let key=world(host).ok_or(lang.text("Abre un mundo local.","Open a local world."))?;
        let mut tracker=Tracker{world:Some(key.clone()),attempted:true,..Default::default()};
        let result=self.restore_checkpoint(host,&key,&mut tracker);
        if result.is_err(){tracker.blocked=true;}
        *self.resume.lock().unwrap_or_else(|e|e.into_inner())=tracker;
        result.map(|found|if found {restored(lang)}else{lang.text("No hay una guía guardada en este mundo y dimensión.",
            "No saved guide in this world and dimension.").into()})
    }

    pub fn tick_resume(&self,host:&mut dyn ClientHost){
        let Some(key)=world(host) else {return};
        let current=guide::mode(host);
        let mut tracker=std::mem::take(&mut *self.resume.lock().unwrap_or_else(|e|e.into_inner()));
        if tracker.world.as_ref()!=Some(&key) {
            // The unload hook normally clears the view first. Also protect
            // a key change that arrives without that hook.
            if tracker.world.is_some() {
                let mut state=self.state();state.clear();state.clip=None;state.demo=false;state.clip_name.clear();
            }
            tracker=Tracker{world:Some(key.clone()),..Default::default()};
        }
        if current!=Some(GameMode::Survival) {
            // Creative and transient join state may never clear a saved
            // survival file. Re-entering survival can attempt a fresh restore.
            if current.is_some() {tracker.attempted=false;tracker.active=None;tracker.encoded=None;tracker.blocked=false;}
            *self.resume.lock().unwrap_or_else(|e|e.into_inner())=tracker;
            return;
        }
        if !tracker.attempted {
            tracker.attempted=true;
            if self.state().mode.is_none() {
                match self.restore_checkpoint(host,&key,&mut tracker){
                    Ok(true)=>{
                        let message=restored(crate::language(host));
                        notice(host,message);
                    }
                    Ok(false)=>{},
                    Err(e)=>{
                        tracker.blocked=true;
                        let lang=crate::language(host);
                        let message=lang.text("No se pudo recuperar la guía","Could not restore the guide");
                        notice(host,format!("{message} · {}",lang.diagnostic(e)));
                    }
                }
            }
        }
        let next=self.state().checkpoint();
        if let Some(next)=next {
            if tracker.active.as_ref().is_none_or(|previous|!previous.same(&next)) {
                // A new guide replaces the previous checkpoint only after the
                // old file has been confirmed to belong to this exact key.
                let result=(||->Result<Vec<u8>,String>{
                    if tracker.blocked || tracker.encoded.is_none(){let _=saved(host,&key)?;}
                    let reuse=tracker.active.as_ref().is_some_and(|old|match (&old.source,&next.source){
                        (None,None)=>true,(Some(a),Some(b))=>Arc::ptr_eq(a,b),_=>false,
                    });
                    let bytes=match tracker.encoded.as_deref().filter(|_|reuse && !tracker.blocked) {
                        Some(old)=>resume_data::relayer(&key,&next,old)?,
                        None=>resume_data::encode(&key,&next)?,
                    };
                    host.data_files().write(&path(&key)?,&bytes).map_err(|e|e.to_string())?;
                    Ok(bytes)
                })();
                match result {
                    Ok(bytes)=>{tracker.encoded=Some(bytes);tracker.blocked=false;}
                    Err(e)=>{
                        tracker.encoded=None;tracker.blocked=true;
                        let lang=crate::language(host);
                        let message=lang.text("No se pudo guardar la guía","Could not save the guide");
                        notice(host,format!("{message} · {}",lang.diagnostic(e)));
                    }
                }
                // Don't retry a failed disk write on every tick. Another
                // position/layer change or a new pin can try again.
                tracker.active=Some(next);
            }
        } else if tracker.active.take().is_some() {
            // The user released, replaced or hid the pinned guide in survival.
            // Delete only the file that still belongs to this key.
            let result=(||->Result<(),String>{
                if saved(host,&key)?.is_some(){host.data_files().delete(&path(&key)?).map_err(|e|e.to_string())?;}
                Ok(())
            })();
            if let Err(e)=result {
                let lang=crate::language(host);
                let message=lang.text("No se pudo quitar la guía guardada","Could not remove the saved guide");
                notice(host,format!("{message} · {}",lang.diagnostic(e)));
            }
            tracker.encoded=None;
        }
        *self.resume.lock().unwrap_or_else(|e|e.into_inner())=tracker;
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::{blueprint::Blueprint,scene::Pose};
    #[test]
    fn recovery_checks_size_before_read_and_detects_changes(){
        use ConfigEntryKind::{File,Folder};
        let max=resume_data::MAX as u64;
        for (kind,size) in [(Folder,1),(File,0),(File,max+1),(File,u64::MAX)]{
            assert!(read_checkpoint(kind,size,||panic!("invalid file must not be read")).is_err());
        }
        assert_eq!(read_checkpoint(File,max,||Err("read".into())).unwrap_err(),"read");
        assert!(read_checkpoint(File,1,||Ok(vec![1,2])).is_err());
        assert!(read_checkpoint(File,2,||Ok(vec![1])).is_err());
        assert_eq!(read_checkpoint(File,2,||Ok(vec![1,2])).unwrap(),[1,2]);
    }
    #[test]
    fn saved_scene_recreates_pose_and_layer_but_never_edit_history() {
        let source=Arc::new(Blueprint::new([3,2,1],vec!["minecraft:stone".into()],vec![1;6]).unwrap());
        let pose=Pose::new([17,64,-25],1,true).unwrap().with_span(source.span);
        let scene=Scene::from_pose(pose);
        assert_eq!(scene.pose(),Some(pose));
        let oriented=Arc::new(source.oriented(pose,source.palette.clone()).unwrap());
        let mut guide=Guide::new(oriented,pose.min,(-64,384)).unwrap();
        guide.restore_layer(Some(1));
        assert_eq!(guide.layer_name(crate::lang::Language::Spanish),"Y 65");
        assert_eq!(guide.total.done,0);
        assert_eq!(guide.total.unknown,6);
        let mut state=State::default();
        state.survival=true;state.scene=Some(scene);state.clip=Some(source);state.mode=Some(Mode::Ghost);
        state.guide=Some(guide);
        let checkpoint=state.checkpoint().unwrap();
        assert_eq!(checkpoint.pose,pose);assert_eq!(checkpoint.layer,Some(1));
        let key=WorldKey::new("Test","minecraft:overworld").unwrap();
        let bytes=resume_data::encode(&key,&checkpoint).unwrap();
        state.shortcut(crate::shortcuts::Shortcut::AllLayers);
        let all=state.checkpoint().unwrap();
        let updated=resume_data::relayer(&key,&all,&bytes).unwrap();
        let restored=resume_data::decode(&key,&updated).unwrap();
        assert_eq!((restored.pose,restored.layer),(pose,None));
        assert!(restored.source.unwrap().same_blocks(checkpoint.source.as_ref().unwrap()));
        assert!(state.prepare(crate::scene::Operation::Place).is_err());
        state.clear();
        assert!(state.checkpoint().is_none());
    }
}
