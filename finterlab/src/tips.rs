//! A single dwell timer per open screen. Text is resolved only after hovering.
use crate::{interface::Edit,outline::Change, panel::*, shelf::{Click,Page,Panel,Rect,inside},shortcuts::Shortcut as Key};
use mod_api::DrawContext;

pub type Hover=(Click,Rect,u64);

pub fn message(p:&Panel,c:Click)->String {
    use Click::*;
    let t=|es,en|p.lang.text(es,en);
    if matches!(c,Place|Check|Guide) && let Some(e)=&p.pose_error {return e.clone();}
    if p.blocked(c) {return t("Operación en curso. Espera o cancela en Construcción.","Operation in progress. Wait or cancel in Building.").into();}
    let key=match c {
        Capture(k)=>Some(k),Move=>Some(Key::Move),Rings=>Some(Key::Rings),
        Layer(0)=>Some(Key::AllLayers),Layer(1)=>Some(Key::Up),Layer(_)=>Some(Key::Down),
        ToggleSmart=>Some(Key::Smart),Guide|Place=>Some(Key::Place),Undo=>Some(Key::Undo),
        Redo=>Some(Key::Redo),Outline(Change::Cycle)=>Some(Key::Outline),_=>None,
    };
    if let Some(k)=key {
        let action=match k {
            Key::Menu=>t("Abre FinterLab en un mundo local.","Open FinterLab in a local world."),
            Key::Move=>t("Mueve con el botón central. Desfija la guía.","Move with middle mouse. Unpins the guide."),
            Key::Rings=>t("Gira en pasos de 90°. Desfija la guía.","Rotate in 90° steps. Unpins the guide."),
            Key::Place=>t("Supervivencia: fija o sube capa. Creativo: la tecla coloca directamente.","Survival: pin or move up. Creative: the key places immediately."),
            Key::Smart=>t("Supervivencia: un uso por clic con guía fija.","Survival: one use per click with a pinned guide."),
            Key::Outline=>t("Alterna modelos, contornos o ambos en este modo de juego.","Cycle models, outlines or both for this game mode."),
            Key::Up=>t("Sube a la siguiente capa con bloques.","Go up to the next occupied layer."),
            Key::Down=>t("Baja a la capa ocupada anterior.","Go down to the previous occupied layer."),
            Key::AllLayers=>t("Muestra todas las capas de la guía fija.","Show all layers of the pinned guide."),
            Key::Undo=>t("Creativo: deshace el último cambio confirmado.","Creative: undo the last confirmed edit."),
            Key::Redo=>t("Creativo: rehace el cambio deshecho.","Creative: redo the reverted edit."),
        };
        return format!("{} · {action}",p.shortcut(k));
    }
    match c {
        Tab(page)=>match page {
            Page::Project=>t("Consulta el plano y el progreso verificado.","View the plan and verified progress."),
            Page::Builds=>t("Busca, importa o carga un plano.","Find, import or load a plan."),
            Page::Building=>t("Asistencia en supervivencia e historial en creativo.","Survival assistance and creative history."),
            Page::Guide=>t("Transforma el plano y elige capas o vista.","Transform the plan and choose layers or rendering."),
            Page::Materials=>t("Compara una guía fija con las 36 ranuras.","Compare a pinned guide with all 36 slots."),
            Page::Hud=>t("Ajusta la posición y las dos escalas.","Set position and both scales."),
            Page::Controls=>t("Cambia atajos y revisa conflictos.","Change shortcuts and check conflicts."),
            Page::Settings=>t("Configura idioma y avisos.","Set language and notices."),
            Page::Rendering=>t("Ajusta modelos, opacidad y recortes.","Adjust models, opacity and culling."),
            Page::Outline=>t("Elige contornos por estado verificado.","Choose outlines by verified status."),
        },
        Preference(edit)=>match edit {
            Edit::Toggle=>t("Muestra u oculta el HUD del mundo.","Show or hide the in-world HUD."),
            Edit::Compact=>t("Alterna resumen y detalles de la guía.","Switch between summary and detailed guide."),
            Edit::Corner=>t("Cambia de esquina o recupera la posición propia.","Cycle corners or restore custom placement."),
            Edit::Position|Edit::ResetHud=>t("Restaura la esquina inicial y el tamaño del HUD.","Restore default HUD corner and size."),
            Edit::Hud(_)=>t("Cambia solo la escala del HUD.","Scale only the in-world HUD."),
            Edit::Menu(_)=>t("Escala el menú entre 60 y 140 % según el espacio.","Scale the menu from 60 to 140% as space allows."),
            Edit::Language=>t("Alterna Horizon, español e inglés.","Cycle Horizon, Spanish and English."),
            Edit::Notices=>t("Activa consejos y avisos opcionales. Los errores se mantienen.","Toggle tips and notices. Errors stay visible."),
            Edit::ResetGeneral=>t("Restaura idioma, avisos y escala del menú.","Reset language, tips and menu scale."),
        },
        Slider(range)=>return message(p,range.adjust(0)),
        DragArea|DragHud=>t("Arrastra para fijar la posición personalizada.","Drag to set a custom position."),
        ResetKeys=>t("Restaura solo los atajos de FinterLab.","Restore only FinterLab shortcuts."),
        SmartSlot(_)=>t("0: solo barra. 1–9: reposición desde la mochila.","0: hotbar only. 1–9: refill from backpack."),
        ToggleOrientation=>t("Propone la orientación al servidor durante el clic.","Propose orientation to the server during the click."),
        ToggleVisual=>t("Muestra instrucciones para orientar el bloque.","Show orientation guidance."),
        ToggleStrict=>t("Estricta bloquea casos manuales. Permisiva deja pasar el clic.","Strict blocks manual cases. Permissive lets the click through."),
        RenderMode=>t("Alterna sólido y transparente. Solo cambia la vista.","Switch solid and transparent preview."),
        Faces=>t("Omite caras internas para reducir el dibujo.","Skip internal faces to reduce drawing."),
        Frustum=>t("Descarta secciones fuera del campo visual.","Cull sections outside the field of view."),
        Strength(_)=>t("Ajusta la opacidad relativa del holograma.","Adjust relative hologram opacity."),
        GizmoSize(_)=>t("Escala flechas, anillos y sus zonas de selección.","Scale handles, rings and hit areas."),
        Outline(change)=>match change {
            Change::Color(_)=>t("Cambia el color. RGB libre en Ajustes de mods.","Cycle color. Custom RGB in mod settings."),
            Change::Width(_)=>t("Cambia el grosor en píxeles.","Change stroke width in pixels."),
            Change::Opacity(_)=>t("Ajusta solo la opacidad de líneas.","Adjust line opacity independently."),
            Change::Through=>t("Muestra contornos tras los bloques.","Show outlines through blocks."),
            Change::Errors=>t("Filtra faltantes, incorrectos o ambos.","Filter missing, incorrect or both."),
            Change::Focus=>t("Resalta el objetivo de la mira.","Highlight the crosshair target."),
            Change::Advance=>t("Sube al verificar la capa completa.","Move up after verifying the entire layer."),
            Change::Reset=>t("Restaura contornos en ambos modos.","Reset outlines for both game modes."),
            Change::Cycle=>return String::new(),
        },
        Navigate(_)=>t("Recorre errores verificados en la vista actual.","Browse verified errors in the current view."),
        MatScope(_)=>t("Cuenta el plano o la capa sin mover la guía.","Count the plan or layer without moving the guide."),
        MatPrev|Prev=>t("Página anterior.","Previous page."),
        MatNext|Next=>t("Página siguiente.","Next page."),
        MatSearch=>t("Busca por nombre o identificador de objeto.","Search by item name or ID."),
        MatFilter=>t("Todos, faltantes, pendientes, suficientes o completos.","All, missing, pending, sufficient or complete."),
        MatSort=>t("Ordena por falta, nombre, pendiente o total.","Sort by shortage, name, pending or total."),
        MatExport=>t("Exporta la lista filtrada a FinterLab-materials.tsv.","Export filtered list to FinterLab-materials.tsv."),
        MatReset|Reset=>t("Borra la búsqueda.","Clear search."),
        StopBuild=>t("Pide al servidor cancelar antes de crear entidades.","Request cancellation before entity creation."),
        Close=>t("Cierra el menú y vuelve al mundo.","Close the menu and return to the world."),
        OpenFolder=>t("Copia archivos en la carpeta y pulsa Actualizar.","Copy files to the folder, then refresh."),
        Refresh=>t("Vuelve a leer la carpeta actual.","Reload the current folder."),
        Parent=>t("Sube una carpeta.","Go to parent folder."),
        Select(i)=>return p.entries.get(i).map(|e|e.name.clone()).unwrap_or_default(),
        Search=>t("Busca por nombre de archivo.","Search by file name."),
        Name=>t("Escribe un nombre nuevo sin extensión.","Enter a new name without extension."),
        Filter(_)=>t("Filtra archivos por formato.","Filter files by format."),
        Sort=>t("Nombre, tamaño, tipo, uso reciente o bloques. El recuento puede tardar.","Name, size, type, recent or blocks. Counting can take time."),
        View(_)|Model=>t("Gira solo la miniatura.","Rotate only the preview."),
        Preview=>t("Prepara una miniatura del plano activo.","Prepare an active plan preview."),
        Show=>t("Abre la vista en el mundo. Ajusta y confirma después.","Preview in the world. Adjust and confirm later."),
        Save=>t("Guarda una copia Sponge sin sobrescribir.","Save a Sponge copy without overwriting."),
        Rotate=>t("Gira el plano 90° y desfija la guía.","Rotate the plan 90° and unpin."),
        Flip=>t("Refleja el plano en X y desfija la guía.","Mirror the plan on X and unpin."),
        Overlay=>t("Creativo: permite reemplazar bloques al colocar.","Creative: allow replacement during placement."),
        Check=>t("Valida el destino sin escribir bloques.","Check the destination without writing blocks."),
        Cancel=>t("Vuelve sin aplicar cambios.","Go back without changes."),
        Confirm=>t("Confirma la operación indicada.","Confirm the displayed operation."),
        Hide=>t("Quita la vista tras confirmar. Conserva la copia.","Remove the preview after confirmation. Keep the copy."),
        Paste=>t("Vuelve a mostrar la copia en el mundo.","Show the clipboard in the world again."),
        Capture(_)|Bind|Move|Rings|Guide|Layer(_)|ToggleSmart|Place|Undo|Redo=>return String::new(),
    }.into()
}

pub fn draw(d:&mut dyn DrawContext,p:&Panel,targets:&[(Rect,Click)],mouse:[f32;2],now:u64)->Option<Hover> {
    if p.drag.is_some() || p.sliding.is_some() || p.capture.is_some(){return None;}
    let &(rect,action)=targets.iter().rev().find(|(r,_)|inside(*r,mouse))?;
    let since=p.hover.filter(|&(a,r,_)|a==action && rect==r).map_or(now,|h|h.2);
    if now.saturating_sub(since)>=350 {
        let [sw,sh]=d.size();
        let text=message(p,action).replace('§',"");
        let limit=(sw-18.).min(224.);
        if limit<20. || sh<52. {return None;}
        let mut lines=vec![String::new()];
        for word in text.split_whitespace(){
            let i=lines.len()-1;
            if !lines[i].is_empty() && d.text_width(&lines[i])+d.text_width(word)+5.>limit {
                if i==3 {break;}
                lines.push(String::new());
            }
            let i=lines.len()-1;
            if !lines[i].is_empty(){lines[i].push(' ');}
            lines[i].push_str(word);
        }
        let w=lines.iter().map(|s|d.text_width(s)).fold(0.,f32::max).min(limit)+12.;
        let h=lines.len() as f32*11.+8.;
        let x=(mouse[0]+7.).min(sw-w-2.).max(1.);
        let y=if rect[1]+rect[3]+h+5.<=sh {rect[1]+rect[3]+3.}else{(rect[1]-h-3.).max(0.)};
        d.fill([x,y,w,h],LILAC);
        d.fill([x+1.,y+1.,w-2.,h-2.],BG);
        for (i,s) in lines.iter().enumerate(){
            let text=crate::guide::fit(s,false,limit,|v|d.text_width(v));
            d.text(&text,[x+6.,y+5.+11.*i as f32],PAPER,false);
        }
    }
    Some((action,rect,since))
}
