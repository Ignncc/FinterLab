//! Applied Horizon language. The native plan checker has no client session.
#[derive(Clone,Copy,Default,Debug,PartialEq,Eq)]
pub enum Language { #[default] Spanish, English }
impl Language {
    pub fn from_code(code:Option<&str>)->Self {
        match code.and_then(|s|s.split(['_','-']).next()) {
            Some(id) if id.eq_ignore_ascii_case("en")=>Self::English,
            _=>Self::Spanish,
        }
    }
    pub fn text(self,es:&'static str,en:&'static str)->&'static str {
        if self==Self::English {en}else{es}
    }

    // The portable codecs and planner also run without a client. Translate
    // their diagnostics at the UI boundary, leaving any supplied ID, file
    // name or host error following the separator completely untouched.
    pub fn diagnostic(self,message:String)->String {
        if self==Self::Spanish {return message;}
        let (key,detail)=message.split_once(" · ").map_or((message.as_str(),None),|(k,v)|(k,Some(v)));
        let english=match key {
            crate::blueprint::LIMIT=>"Invalid dimensions or insufficient memory for this plan.",
            "Con entidades, gira solo en Y o usa el espejo."=>"With entities, rotate only around Y or use Mirror.",
            "Copia incompleta o no válida."=>"Incomplete or invalid clipboard.",
            "Índice de material incorrecto."=>"Invalid material index.",
            "La selección no contiene bloques ni entidades compatibles."=>"The selection has no supported blocks or entities.",
            "Entidad o posición no válida."=>"Invalid entity or position.",
            "Estado de bloque no válido."=>"Invalid block state.",
            "Demasiados estados distintos."=>"Too many distinct block states.",
            "El plano supera el límite de transferencia o guardado."=>"Plan exceeds the transfer or save limit.",
            "Datos de entidades no válidos."=>"Invalid entity data.",
            "Archivo NBT incompleto o incompatible."=>"Incomplete or incompatible NBT file.",
            "Datos especiales de bloque incompatibles. Revisa el plano original."=>"Unsupported block data. Check the original plan.",
            "Los datos de bloque no coinciden con las posiciones del plano."=>"Block data does not match plan positions.",
            "Archivo demasiado grande o complejo para FinterLab."=>"File too large or complex for FinterLab.",
            "Una región de Litematica excede el límite de 64 MiB de celdas. Divide el plano."=>"A Litematica region exceeds the 64 MiB cell limit. Split the plan.",
            "Regiones demasiado separadas para la memoria del plano."=>"Regions too far apart for the plan memory limit.",
            "Se requiere .schematic Alpha."=>"An Alpha .schematic is required.",
            "Usa Sponge .schem v1–3 o .schematic Alpha."=>"Use Sponge .schem v1–3 or Alpha .schematic.",
            "Ningún bloque ni entidad compatible con este registro."=>"No blocks or entities supported by this registry.",
            "Sponge admite hasta 32767 por eje."=>"Sponge supports up to 32767 blocks per axis.",
            "Sin bloques dentro de la altura del mundo. Mueve el plano."=>"No blocks within build height. Move the plan.",
            "Archivo de recuperación no válido."=>"Invalid recovery file.",
            "La guía guardada supera 64 MiB."=>"Saved guide exceeds 64 MiB.",
            "La guía guardada cambió durante la lectura."=>"Saved guide changed while being read.",
            "Guía guardada incompleta o incompatible."=>"Incomplete or incompatible saved guide.",
            "El archivo de guardado corresponde a otro mundo."=>"Save file belongs to a different world.",
            "La guía guardada pertenece a otro mundo o dimensión."=>"Saved guide belongs to a different world or dimension.",
            "No se pudo leer la altura del mundo."=>"Could not read world height.",
            "Falta el modelo de reserva de la vista previa."=>"The fallback preview model is missing.",
            "Nombre de archivo no válido."=>"Invalid file name.",
            "Ruta no válida."=>"Invalid path.",
            "Escribe un nombre simple de hasta 48 caracteres, sin extensión."=>"Use a simple name of up to 48 characters without an extension.",
            "No se pudo abrir la carpeta"=>"Could not open folder",
            "Estado desconocido o vacío."=>"Unknown or empty block state.",
            "No se pudo leer el estado."=>"Could not read block state.",
            "Bloque con datos no admitidos"=>"Unsupported block data",
            "La copia desde el mundo no incluye contenedores. Usa un plano sin objetos."=>"World copies exclude containers. Use a plan without items.",
            "El juego no reconoce el estado de este bloque."=>"The game does not recognize this block state.",
            "La selección supera los 64 MiB de celdas. Divídela en partes."=>"Selection exceeds 64 MiB of cells. Split it into parts.",
            "Entra en un mundo local."=>"Enter a local world.",
            "Zona sin cargar"=>"Unloaded area",
            "Estado desconocido."=>"Unknown block state.",
            "Demasiados materiales diferentes."=>"Too many different materials.",
            "No se pudieron comprobar las entidades."=>"Could not check entities.",
            "Propiedad de bloque incorrecta."=>"Invalid block property.",
            "Eje desconocido."=>"Unknown axis.",
            "Giro vertical incompatible. Usa /flab paste y gira en Y."=>"Cannot tilt this block. Use /flab paste and rotate around Y.",
            "Bloque ausente o incompatible"=>"Missing or incompatible block",
            "Estado desconocido o vacío"=>"Unknown or empty block state",
            "Este bloque no admite ese eje."=>"This block does not support that axis.",
            "No se pudo reflejar el bloque."=>"Could not mirror block.",
            "No se pudo girar el bloque."=>"Could not rotate block.",
            "Estado girado desconocido"=>"Unknown rotated block state",
            "No se pudo recuperar un estado."=>"Could not retrieve block state.",
            "Falló la verificación del plano."=>"Plan verification failed.",
            "Archivo ausente"=>"Missing file",
            "El archivo supera 16 MiB."=>"File exceeds 16 MiB.",
            "Canal no disponible."=>"Channel unavailable.",
            "No se pudo enviar el plano"=>"Could not send plan",
            "No hay mundo local."=>"No local world.",
            "Transferencia interrumpida. Vuelve a enviar el plano."=>"Transfer interrupted. Send the plan again.",
            "Solo el dueño del mundo en creativo y sin otros jugadores puede editar."=>"Only the world owner can edit, alone in creative.",
            "Regresa a la dimensión de la edición."=>"Return to the dimension of the edit.",
            "No hay un mundo activo."=>"No active world.",
            "Fuera del mundo o zona sin cargar."=>"Outside the world or in an unloaded area.",
            "Cambió el contenido de un bloque. Revísalo antes de deshacer."=>"Block contents changed. Check them before undoing.",
            "Hay un bloque en el camino. Activa Superponer en F8 o usa /flab overlay on."=>"A block is in the way. Enable Overlay in F8 or use /flab overlay on.",
            "La construcción te atravesaría. Apártate e inténtalo de nuevo."=>"The build would overlap you. Move away and try again.",
            "Posición del jugador no válida."=>"Invalid player position.",
            "Falló una escritura. Se restauraron los cambios."=>"Write failed. Changes rolled back.",
            "Colocación cancelada. Se restauraron los cambios."=>"Placement cancelled. Changes rolled back.",
            "No se pudo restaurar toda la zona. Revisa el mundo de prueba."=>"Could not restore the entire area. Check the test world.",
            "No hay más pasos en este historial de FinterLab."=>"No more steps in this FinterLab history.",
            "Vuelve a la dimensión de la última colocación."=>"Return to the dimension of the last placement.",
            "No hay memoria disponible para esta edición."=>"Not enough memory for this edit.",
            "Hay una edición en curso. Espera a que termine."=>"An edit is in progress. Wait for it to finish.",
            "Acción desconocida."=>"Unknown action.",
            "Posición o giro no válido."=>"Invalid position or rotation.",
            "Falta un bloque del arco."=>"Missing arch block.",
            "Sin memoria para la construcción."=>"Not enough memory for the build.",
            "Petición de historial no válida."=>"Invalid history request.",
            _=>return message,
        };
        if let Some(detail)=detail {format!("{english} · {detail}")}else{english.into()}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagnostics_preserve_file_names_block_ids_and_host_errors(){
        for detail in ["mi casa · Álamo.schem","mod:state[axis=z]","Host: read failed"] {
            let message=format!("Archivo ausente · {detail}");
            assert_eq!(Language::Spanish.diagnostic(message.clone()),message);
            assert_eq!(Language::English.diagnostic(message),format!("Missing file · {detail}"));
        }
        assert_eq!(Language::English.diagnostic("SDK error 17".into()),"SDK error 17");
    }
}
