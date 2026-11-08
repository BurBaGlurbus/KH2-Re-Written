//! Opens an installed pre-rendered movie (`zmovie/en/<name>.mp4`) for the
//! event player and the title demo: the mask comes from the bound
//! executable (`data::movie_cipher`), the decoding from `movie`.
use data::{movie_cipher, probe_source::ProbeSource};

/// The language folder the Steam US build reads (FUN_1402db1c0 picks `jp`
/// only for regions 0 and 7; the install has no `jp` folder).
pub const LANGUAGE: &str = "en";

struct Source(movie_cipher::Movie);

impl movie::Source for Source {
    fn len(&self) -> u64 {
        self.0.len()
    }

    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        self.0.read_at(offset, buf)
    }
}

/// Opens movie `name` of the bound installation and starts decoding it.
pub fn open(source: &ProbeSource, name: &str) -> Result<movie::Movie, Box<dyn std::error::Error>> {
    let mask = movie_cipher::mask_from_executable(&source.read_executable()?)?;
    let path = source.movie_path(LANGUAGE, name)?;
    let file = movie_cipher::Movie::open(&path, mask)?;
    Ok(movie::Movie::open(Box::new(Source(file)))?)
}
