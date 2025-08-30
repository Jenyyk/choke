use bincode::{Decode, Encode};
use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::{BufWriter, Read, Write};
use std::io::{Seek, SeekFrom};
use std::sync::LazyLock;
use std::sync::{Arc, Mutex, RwLock};

static DATABASE_BASE_PATH: &str = "channels/";
static LOCK_MAP: LazyLock<Mutex<HashMap<String, Arc<RwLock<()>>>>> = LazyLock::new(|| {
    let mut map = HashMap::new();
    populate_lockmap(&mut map);
    Mutex::new(map)
});

#[derive(Encode, Decode)]
pub struct Message {
    author_name: String,
    text: String,
}

pub fn post_message<T>(
    channel_name: T,
    text: T,
    author_name: T,
) -> Result<(), Box<dyn std::error::Error>>
where
    T: Into<String>,
{
    let message = Message {
        author_name: author_name.into(),
        text: text.into(),
    };
    let channel_name: String = channel_name.into();

    let lock = get_lock_obj(&channel_name)?;

    let message_bytes = bincode::encode_to_vec(message, bincode::config::standard())?;
    let bytes_len = message_bytes.len() as u32;

    let _write_lock = lock.write();

    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(format!("{DATABASE_BASE_PATH}{channel_name}"))?;

    let mut writer = BufWriter::new(file);
    writer.write_all(&message_bytes)?;
    writer.write_all(&bytes_len.to_le_bytes())?;
    writer.flush()?;

    Ok(())
}

pub fn read_10_messages(
    channel_name: impl Into<String>,
    message_offset: u32,
) -> Result<Vec<Message>, Box<dyn std::error::Error>> {
    let channel_name: String = channel_name.into();
    let mut channel_file = OpenOptions::new()
        .read(true)
        .write(false)
        .open(format!("{DATABASE_BASE_PATH}{channel_name}"))?;

    channel_file.seek(SeekFrom::End(0))?;

    for _ in 0..message_offset {
        let _ = read_message(&channel_name, &mut channel_file);
    }

    let mut results: Vec<Message> = Vec::with_capacity(10);
    for _ in 0..10 {
        let read_message = read_message(&channel_name, &mut channel_file);
        if read_message.is_err() {
            break;
        }
        // safe unwrap
        results.push(read_message.unwrap());
    }

    Ok(results)
}

/// File is expected to be seeked from the last message
fn read_message(
    channel_name: impl Into<String>,
    file: &mut std::fs::File,
) -> Result<Message, Box<dyn std::error::Error>> {
    let channel_name = channel_name.into();
    let lock = get_lock_obj(&channel_name)?;

    let read_lock = lock.read();
    let mut len_buf = [0u8; 4];
    file.seek(SeekFrom::Current(-4))?;
    file.read_exact(&mut len_buf)?;
    let len = u32::from_le_bytes(len_buf) as usize;

    let mut data = vec![0u8; len];
    file.seek(SeekFrom::Current(-4 - (len as i64)))?;
    file.read_exact(&mut data)?;
    file.seek(SeekFrom::Current(-(len as i64)))?;
    drop(read_lock);

    match bincode::decode_from_slice::<Message, bincode::config::Configuration>(
        &data,
        bincode::config::standard(),
    ) {
        Ok(decoded) => Ok(decoded.0),
        Err(e) => Err(e.into()),
    }
}

fn populate_lockmap(map: &mut HashMap<String, Arc<RwLock<()>>>) {
    for file in std::fs::read_dir(DATABASE_BASE_PATH).unwrap() {
        let file_name = file.unwrap().file_name().to_string_lossy().into_owned();
        map.insert(file_name, Arc::new(RwLock::new(())));
    }
}

fn get_lock_obj(
    channel_name: impl Into<String>,
) -> Result<Arc<RwLock<()>>, Box<dyn std::error::Error>> {
    let channel_name: String = channel_name.into();
    let lock = {
        let guard = LOCK_MAP.lock()?;
        match guard.get(&channel_name).cloned() {
            Some(lock) => lock,
            None => return Err("Channel not found".into()),
        }
    };
    Ok(lock)
}
