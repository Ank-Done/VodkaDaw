//! The commands of a sitting for the singing voice (`crate::sing`): what is there, sing a line, bring the program in.
use super::*;
use crate::sing::score::Job;

impl Session {
    fn singer_folder(&self) -> Option<String> {
        self.settings().singer_folder
    }

    /// Whether the singing program is there, its voices with their credit and terms, and what a download would be.
    pub fn singer_status(&self) -> Value {
        self.singer.status(&self.home, self.singer_folder().as_deref())
    }

    /// The person chose the folder of the singing program in a question of the system. It is remembered only
    /// when the program is really in it; otherwise a sentence says what was looked for.
    pub fn singer_chosen(&self, folder: &Path) -> Said<Value> {
        if crate::sing::program_in(folder).is_none() {
            return Err(say("En esa carpeta no está el programa de canto. Elige la carpeta que contiene «OpenUtau.Cli.exe» o la carpeta «current».", "The singing program is not in that folder. Choose the folder that holds \"OpenUtau.Cli.exe\" or the folder \"current\"."));
        }
        let text = folder.to_string_lossy().into_owned();
        self.change_settings(|s| s.singer_folder = Some(text));
        Ok(self.singer_status())
    }

    /// Sings a line and takes the sound into the project. Answers with the sample, its picture, and where in the
    /// sound the line starts. It takes as long as the line is long: call it off the threads that answer the window.
    /// How far it is comes as `singer` events.
    pub fn sing(&self, job: Job) -> Said<Value> {
        let to_page = self.tell.clone();
        let sung = self.singer.sing(&self.home, self.singer_folder().as_deref(), &self.studio.store, &job, &|step, share| to_page.tell("singer", json!({ "step": step, "share": share })))?;
        Ok(json!({ "sample": sung.kept.sample, "peaks": peaks::base64_f32(&peaks::peaks(&sung.kept.sound, PEAKS)), "leadMs": sung.lead_ms, "ms": sung.ms }))
    }

    pub fn sing_stop(&self) {
        self.singer.stop();
    }

    /// Starts the download of the singing program and comes back at once. Only ever called when the person
    /// pressed the button that names its size, its source and the terms of the voice.
    pub fn singer_fetch(&self) -> Said<()> {
        let to_page = self.tell.clone();
        self.singer.fetch(&self.home, move |news| to_page.tell("singer", json!({ "fetch": news })))
    }

    pub fn singer_fetch_stop(&self) {
        self.singer.stop_fetch();
    }
}
