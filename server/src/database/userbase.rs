use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter, Read, Write};
use std::sync::Mutex;

use bincode::{Decode, Encode};
use serde::{Deserialize, Serialize};
#[derive(Clone, Encode, Decode, Serialize, Deserialize)]
pub struct User {
    pub name: String,
    pub password: String,
}

static LOCK: Mutex<()> = Mutex::new(());
static DATABASE_PATH: &str = "users.db";

pub fn add_user<T>(name: T, password: T) -> Result<(), Box<dyn std::error::Error>>
where
    T: Into<String>,
{
    let user = User {
        name: name.into(),
        password: password.into(),
    };
    let user_bytes = bincode::encode_to_vec(&user, bincode::config::standard())?;
    let bytes_len = user_bytes.len() as u32;

    let _write_lock = LOCK.lock();

    let database_file = OpenOptions::new()
        .append(true)
        .create(true)
        .open(DATABASE_PATH)?;

    let mut writer = BufWriter::new(database_file);
    writer.write_all(&bytes_len.to_le_bytes())?;
    writer.write_all(&user_bytes)?;
    writer.flush()?;

    Ok(())
}

pub fn get_user_by_username(
    name: impl Into<String>,
) -> Result<Option<User>, Box<dyn std::error::Error>> {
    let into_name = name.into();
    let users = query_database(|user| user.name == into_name)?;
    // we take first as usernames will be unique
    if let Some(user) = users.first() {
        return Ok(Some(user.clone()));
    }
    Ok(None)
}

fn query_database<F>(query: F) -> Result<Vec<User>, Box<dyn std::error::Error>>
where
    F: Fn(&User) -> bool,
{
    let database_file = match File::open(DATABASE_PATH) {
        Ok(file) => file,
        Err(e) => match e.kind() {
            std::io::ErrorKind::NotFound => {
                let _write_lock = LOCK.lock();
                // first create it (forced write mode)
                std::fs::File::create(DATABASE_PATH)?;
                // then open in read-only
                File::open(DATABASE_PATH)?
            }
            _ => return Err(e.into()),
        },
    };

    let mut reader = BufReader::new(database_file);
    let mut matches = Vec::new();

    loop {
        let mut len_buf = [0u8; 4];
        if reader.read_exact(&mut len_buf).is_err() {
            break; // reached invalid data
        }

        let len = u32::from_le_bytes(len_buf) as usize;

        let mut data = vec![0u8; len];
        if reader.read_exact(&mut data).is_err() {
            break; // reached invalid data
        }

        if let Ok(decoded) = bincode::decode_from_slice::<User, bincode::config::Configuration>(
            &data,
            bincode::config::standard(),
        ) {
            let user = decoded.0;
            if query(&user) {
                matches.push(user);
            }
        }
    }

    Ok(matches)
}
