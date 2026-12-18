use std::{
    env,
    fs::{self, File},
    io::{self, BufReader, Cursor, Read},
    path::{Path, PathBuf},
};
use zip::{result::ZipError, ZipArchive};

enum AssetReader {
    Loose(File),
    Archived(Cursor<Vec<u8>>),
}

impl Read for AssetReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Loose(file) => file.read(buf),
            Self::Archived(cursor) => cursor.read(buf),
        }
    }
}

enum DataSource {
    Directory(PathBuf),
    Archive(ZipArchive<BufReader<File>>),
}

impl DataSource {
    fn mount(path: &Path) -> io::Result<Self> {
        if fs::metadata(path)?.is_dir() {
            info!("Mounted loose data directory: {}", path.display());
            return Ok(Self::Directory(path.to_path_buf()));
        }

        let archive = ZipArchive::new(BufReader::new(File::open(path)?))?;
        info!("Mounted ZIP data archive: {}", path.display());
        Ok(Self::Archive(archive))
    }

    fn open(&mut self, name: &str) -> io::Result<Option<AssetReader>> {
        match self {
            Self::Directory(path) => open_loose(&path.join(name)),
            Self::Archive(archive) => match archive.by_name(name) {
                Ok(mut entry) if entry.is_file() => {
                    let mut contents = Vec::new();
                    entry.read_to_end(&mut contents)?;
                    Ok(Some(AssetReader::Archived(Cursor::new(contents))))
                }
                Ok(_) | Err(ZipError::FileNotFound) => Ok(None),
                Err(error) => Err(error.into()),
            },
        }
    }
}

fn open_loose(path: &Path) -> io::Result<Option<AssetReader>> {
    match File::open(path) {
        Ok(file) if file.metadata()?.is_file() => Ok(Some(AssetReader::Loose(file))),
        Ok(_) => Ok(None),
        Err(error) => match error.kind() {
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => Ok(None),
            _ => Err(error),
        },
    }
}

pub struct Assets {
    search_path: Vec<DataSource>,
}

impl Assets {
    pub fn new() -> io::Result<Self> {
        let base_dir = env::current_exe()?.with_file_name("");
        let mut search_path = vec![DataSource::mount(&base_dir)?];
        let data_path = env::var_os("OGTA_DATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("gtadata.zip"));
        let data_path = std::path::absolute(data_path)?;

        match DataSource::mount(&data_path) {
            Ok(source) => search_path.push(source),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => warn!("Could not mount {}: {error}", data_path.display()),
        }

        Ok(Self { search_path })
    }

    pub fn open(&mut self, name: &str) -> io::Result<impl Read> {
        // Virtual paths are relative to the mounted root and use forward slashes.
        if name.contains(['\\', ':', '\0'])
            || name.split('/').any(|part| matches!(part, "" | "." | ".."))
        {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("invalid virtual asset path: {name:?}"),
            ));
        }

        if let Some(reader) = self.find(name)? {
            return Ok(reader);
        }

        // OpenGTA retries the whole name in lowercase after searching all mounts.
        let lowercase = name.to_ascii_lowercase();
        if lowercase != name {
            if let Some(reader) = self.find(&lowercase)? {
                return Ok(reader);
            }
        }

        Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("asset {name:?} not found"),
        ))
    }

    fn find(&mut self, name: &str) -> io::Result<Option<AssetReader>> {
        for source in &mut self.search_path {
            if let Some(reader) = source.open(name)? {
                return Ok(Some(reader));
            }
        }
        Ok(None)
    }
}
