use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Lang {
    #[default]
    En,
    Fr,
    Ar,
    Es,
}
impl Lang {
    pub const ALL: [Lang; 4] = [Lang::En, Lang::Fr, Lang::Ar, Lang::Es];
    pub fn short(self) -> &'static str {
        match self {
            Self::En => "EN",
            Self::Fr => "FR",
            Self::Ar => "AR",
            Self::Es => "ES",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Fr => "Français",
            Self::Ar => "ﺔﻴﺑﺮﻌﻟﺍ",
            Self::Es => "Español",
        }
    }
}
pub fn t(lang: Lang, key: &str) -> &'static str {
    let row = match key {
        "open" => [
            "Open media",
            "Ouvrir un média",
            "ﻂﺋﺎﺳﻮﻟﺍ ﺢﺘﻓ",
            "Abrir archivo",
        ],
        "drop" => [
            "Drop your media here",
            "Déposez vos médias ici",
            "ﺎﻨﻫ ﻂﺋﺎﺳﻮﻟﺍ ﺕﺎﻔﻠﻣ ﺖﻠﻓﺃ",
            "Suelta tus archivos aquí",
        ],
        "local" => [
            "Clips save next to the original file.",
            "Les clips sont enregistrés à côté du fichier source.",
            "ﻲﻠﺻﺄﻟﺍ ﻒﻠﻤﻟﺍ ﺐﻧﺎﺠﺑ ﻊﻃﺎﻘﻤﻟﺍ ﻆﻔﺤﺗ",
            "Los clips se guardan junto al archivo original.",
        ],
        "loading" => [
            "Opening media…",
            "Ouverture du média…",
            "ﻂﺋﺎﺳﻮﻟﺍ ﺢﺘﻓ",
            "Abriendo archivo…",
        ],
        "ready" => [
            "Ready for your next clip.",
            "Prêt pour votre prochain clip.",
            "ﻲﻟﺎﺘﻟﺍ ﻊﻄﻘﻤﻠﻟ ﺰﻫﺎﺟ",
            "Todo listo para el próximo clip.",
        ],
        "play" => ["Play", "Lire", "ﻞﻴﻐﺸﺗ", "Reproducir"],
        "pause" => ["Pause", "Pause", "ﺖﻗﺆﻣ ﻑﺎﻘﻳﺇ", "Pausa"],
        "cut" => ["Cut", "Couper", "ﺺﻗ", "Cortar"],
        "delete" => ["Delete", "Supprimer", "ﻑﺬﺣ", "Eliminar"],
        "close_gap" => [
            "Close gap",
            "Fermer le vide",
            "ﻍﺍﺮﻔﻟﺍ ﻕﺎﻠﻏﺇ",
            "Cerrar hueco",
        ],
        "undo" => ["Undo", "Annuler", "ﻊﺟﺍﺮﺗ", "Deshacer"],
        "redo" => ["Redo", "Rétablir", "ﺓﺩﺎﻋﺇ", "Rehacer"],
        "zoom" => ["Zoom", "Zoom", "ﺮﻴﺒﻜﺗ", "Zoom"],
        "magnet" => ["Snap", "Aimant", "ﺓﺍﺫﺎﺤﻣ", "Ajustar"],
        "mute" => ["Mute", "Muet", "ﻢﺘﻛ", "Silencio"],
        "volume" => ["Volume", "Volume", "ﺕﻮﺼﻟﺍ", "Volumen"],
        "speed" => ["Speed", "Vitesse", "ﺔﻋﺮﺴﻟﺍ", "Velocidad"],
        "silence" => [
            "Remove silence",
            "Retirer les silences",
            "ﺖﻤﺼﻟﺍ ﺔﻟﺍﺯﺇ",
            "Eliminar silencio",
        ],
        "music" => ["Music", "Musique", "ﻰﻘﻴﺳﻮﻣ", "Música"],
        "fade_in" => [
            "Fade in",
            "Fondu d’entrée",
            "ﻝﻮﺧﺪﻟﺍ ﻲﺷﺎﻠﺗ",
            "Fundido de entrada",
        ],
        "fade_out" => [
            "Fade out",
            "Fondu de sortie",
            "ﺝﻭﺮﺨﻟﺍ ﻲﺷﺎﻠﺗ",
            "Fundido de salida",
        ],
        "fast" => ["Fast cut", "Coupe rapide", "ﻊﻳﺮﺳ ﺺﻗ", "Corte rápido"],
        "precise" => ["Precise", "Précis", "ﻖﻴﻗﺩ", "Preciso"],
        "skip" => ["Skip", "Passer", "ﺰﻭﺎﺠﺗ", "Omitir"],
        "save" => [
            "Save clip",
            "Enregistrer l’extrait",
            "ﻊﻄﻘﻤﻟﺍ ﻆﻔﺣ",
            "Guardar clip",
        ],
        "start" => ["Start", "Début", "ﺔﻳﺍﺪﺒﻟﺍ", "Inicio"],
        "length" => ["Length", "Durée", "ﺓﺪﻤﻟﺍ", "Duración"],
        "end" => ["End", "Fin", "ﺔﻳﺎﻬﻨﻟﺍ", "Fin"],
        "mark" => [
            "Mark this frame",
            "Annoter cette image",
            "ﺭﺎﻃﺈﻟﺍ ﻰﻠﻋ ﻖﻴﻠﻌﺘﻟﺍ",
            "Marcar fotograma",
        ],
        "markers" => [
            "Marked frames",
            "Images annotées",
            "ﺓﺩﺪﺤﻤﻟﺍ ﺕﺍﺭﺎﻃﺈﻟﺍ",
            "Fotogramas marcados",
        ],
        "new" => [
            "Open another file",
            "Ouvrir un autre fichier",
            "ﺮﺧﺁ ﻒﻠﻣ ﺢﺘﻓ",
            "Abrir otro archivo",
        ],
        "close" => ["Close", "Fermer", "ﻕﺎﻠﻏﺇ", "Cerrar"],
        "minimize" => ["Minimize", "Réduire", "ﺮﻴﻐﺼﺗ", "Minimizar"],
        "maximize" => ["Maximize", "Agrandir", "ﺮﻴﺒﻜﺗ", "Maximizar"],
        "light" => ["Light", "Clair", "ﺢﺗﺎﻓ", "Claro"],
        "dark" => ["Dark", "Sombre", "ﻦﻛﺍﺩ", "Oscuro"],
        "auto" => ["Automatic", "Automatique", "ﻲﺋﺎﻘﻠﺗ", "Automático"],
        "select_file" => [
            "Select video or audio",
            "Sélectionner un média",
            "ﻂﺋﺎﺳﻭ ﻒﻠﻣ ﺮﺘﺧﺍ",
            "Seleccionar archivo",
        ],
        "exporting" => [
            "Saving your clip…",
            "Enregistrement de l’extrait…",
            "ﻊﻄﻘﻤﻟﺍ ﻆﻔﺣ",
            "Guardando clip…",
        ],
        "saved" => [
            "Clip saved",
            "Extrait enregistré",
            "ﻊﻄﻘﻤﻟﺍ ﻆﻔﺣ ﻢﺗ",
            "Clip guardado",
        ],
        "error" => ["Error", "Erreur", "ﺄﻄﺧ", "Error"],
        "cancel" => ["Cancel", "Annuler", "ﺀﺎﻐﻟﺇ", "Cancelar"],
        "note" => ["Note", "Note", "ﺔﻈﺣﺎﻠﻣ", "Nota"],
        "clear" => ["Clear", "Effacer", "ﺢﺴﻣ", "Borrar"],
        "select" => ["Select", "Sélectionner", "ﺩﺪﺣ", "Seleccionar"],
        "arrow" => ["Arrow", "Flèche", "ﻢﻬﺳ", "Flecha"],
        "box" => ["Box", "Rectangle", "ﻞﻴﻄﺘﺴﻣ", "Rectángulo"],
        "highlight" => ["Highlight", "Surligner", "ﺰﻴﻴﻤﺗ", "Resaltar"],
        "text" => ["Text", "Texte", "ﺺﻧ", "Texto"],
        "number" => ["Number", "Numéro", "ﻢﻗﺭ", "Número"],
        "brush" => ["Brush", "Pinceau", "ﺓﺎﺷﺮﻓ", "Pincel"],
        "save_image" => [
            "Save image",
            "Enregistrer l’image",
            "ﺓﺭﻮﺼﻟﺍ ﻆﻔﺣ",
            "Guardar imagen",
        ],
        "export_pngs" => ["Export PNGs", "Exporter PNG", "PNG ﺮﻳﺪﺼﺗ", "Exportar PNG"],
        "export_pdf" => [
            "Export PDF",
            "Exporter PDF",
            "ﻑﺇ ﻱﺩ ﻲﺑ ﺮﻳﺪﺼﺗ",
            "Exportar PDF",
        ],
        "audio_only" => [
            "Audio preview",
            "Aperçu audio",
            "ﺕﻮﺼﻟﺍ ﺔﻨﻳﺎﻌﻣ",
            "Vista previa de audio",
        ],
        "loop_music" => [
            "Loop music",
            "Répéter la musique",
            "ﻰﻘﻴﺳﻮﻤﻟﺍ ﺭﺍﺮﻜﺗ",
            "Repetir música",
        ],
        "no_music_yet" => [
            "A2: music from a file (Music…)",
            "A2 : musique depuis un fichier",
            "A2: ﻒﻠﻣ ﻦﻣ ﻰﻘﻴﺳﻮﻣ",
            "A2: música desde un archivo",
        ],
        "remove_music" => [
            "Remove music",
            "Retirer la musique",
            "ﻰﻘﻴﺳﻮﻤﻟﺍ ﺔﻟﺍﺯﺇ",
            "Eliminar música",
        ],
        "add_music" => [
            "Add music",
            "Ajouter une musique",
            "ﻰﻘﻴﺳﻮﻣ ﺔﻓﺎﺿﺇ",
            "Añadir música",
        ],
        "offset" => ["Offset", "Décalage", "ﺔﺣﺍﺯﺈﻟﺍ", "Desplazamiento"],
        "processing" => [
            "Analyzing media…",
            "Analyse du média…",
            "ﻂﺋﺎﺳﻮﻟﺍ ﻞﻴﻠﺤﺗ",
            "Analizando archivo…",
        ],
        "format" => [
            "Video & audio",
            "Vidéo et audio",
            "ﺕﻮﺻﻭ ﻮﻳﺪﻴﻓ",
            "Vídeo y audio",
        ],
        "clip_controls" => [
            "Space play · C cut · Delete remove · Ctrl+Z undo · Enter save",
            "Espace lire · C couper · Suppr retirer · Ctrl+Z annuler · Entrée enregistrer",
            "ﺢﻴﺗﺎﻔﻤﻟﺍ ﺔﺣﻮﻟ ﺕﺍﺭﺎﺼﺘﺧﺍ",
            "Espacio reproducir · C cortar · Supr quitar · Ctrl+Z deshacer · Intro guardar",
        ],
        "annotation" => [
            "Draw on the frame",
            "Dessiner sur l’image",
            "ﺭﺎﻃﺈﻟﺍ ﻰﻠﻋ ﻢﺳﺭﺍ",
            "Dibujar en el fotograma",
        ],
        "select_piece" => [
            "Select pieces to edit",
            "Choisir les morceaux à modifier",
            "ﻞﻳﺪﻌﺘﻠﻟ ﻊﻃﺎﻘﻤﻟﺍ ﺮﺘﺧﺍ",
            "Seleccionar fragmentos",
        ],
        "export_fast_hint" => [
            "Fast cuts preserve compatible streams.",
            "La coupe rapide conserve les flux compatibles.",
            "ﺓﺩﻮﺠﻟﺍ ﻰﻠﻋ ﻆﻓﺎﺤﻳ ﻊﻳﺮﺳ ﺺﻗ",
            "El corte rápido conserva flujos compatibles.",
        ],
        "export_precise_hint" => [
            "Precise exports re-encode the selection.",
            "Les exports précis réencodent la sélection.",
            "ﺰﻴﻣﺮﺘﻟﺍ ﺪﻴﻌﻳ ﻖﻴﻗﺩ ﺮﻳﺪﺼﺗ",
            "Las exportaciones precisas recodifican la selección.",
        ],
        "restore" => ["Restore", "Restaurer", "ﺓﺩﺎﻌﺘﺳﺍ", "Restaurar"],
        _ => ["", "", "", ""],
    };
    row[match lang {
        Lang::En => 0,
        Lang::Fr => 1,
        Lang::Ar => 2,
        Lang::Es => 3,
    }]
}
