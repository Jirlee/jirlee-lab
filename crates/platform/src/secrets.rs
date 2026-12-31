//! The key to the history, in the password store of the desktop.
//!
//! Whatever the desktop uses for passwords answers to the same name on the session bus. On a desktop without
//! such a store the key is in a file that only the user's own account may read.

use std::collections::HashMap;
use std::fs;
use std::sync::{Mutex, PoisonError};

use futures::{StreamExt as _, executor};
use jirlee_core::vault::Key;
use jirlee_core::{files, paths};
use serde::{Deserialize, Serialize};
use zbus::Connection;
use zbus::zvariant::{DynamicType, ObjectPath, OwnedObjectPath, OwnedValue, Type, Value};

use crate::{APP_ID, Error, Result};

const STORE: &str = "org.freedesktop.secrets";
const SERVICE: &str = "org.freedesktop.Secret.Service";
const COLLECTION: &str = "org.freedesktop.Secret.Collection";
const ITEM: &str = "org.freedesktop.Secret.Item";
const PROMPT: &str = "org.freedesktop.Secret.Prompt";
const ROOT: ObjectPath<'static> = ObjectPath::from_static_str_unchecked("/org/freedesktop/secrets");
/// What the store answers when there is nothing: no collection, or no question to the user.
const NOTHING: &str = "/";

/// Where the key is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// In the password store of the desktop, which the user's password protects.
    PasswordStore,
    /// In a file, because this desktop has no password store.
    File,
}

/// The key, and where it was.
#[derive(Debug)]
pub struct Found {
    /// What opens the history.
    pub key: Key,
    /// Where it is kept.
    pub place: Place,
}

/// Two threads that both make a new key would each believe in their own.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Finds the key. A new one is made only if `may_create`: when there is a history already, another key would
/// be of no use, and `None` says that its own is gone.
///
/// If the store is locked, `ask` lets the desktop ask for the password, which takes as long as the user does.
/// So this is not for the interface's thread.
pub fn key(ask: bool, may_create: bool) -> Result<Option<Found>> {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    executor::block_on(async {
        if let Some(store) = Store::open().await? {
            return Ok(store.key(ask, may_create).await?.map(|key| Found { key, place: Place::PasswordStore }));
        }
        match key_in_file() {
            Some(key) => Ok(Some(Found { key, place: Place::File })),
            None if may_create => {
                let key = Key::random()?;
                files::replace(&paths::key_file(), key.to_text().as_bytes())?;
                Ok(Some(Found { key, place: Place::File }))
            }
            // it may be in the store of another session
            None => Err(Error::PasswordStore("there is none".into())),
        }
    })
}

/// Deletes the key, so that nobody can read what it has encrypted, not even from a copy.
pub fn forget_key() -> Result<()> {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let file = files::erase(&paths::key_file());
    executor::block_on(async {
        match Store::open().await? {
            Some(store) => store.forget().await,
            None => Ok(()),
        }
    })?;
    Ok(file?)
}

fn key_in_file() -> Option<Key> {
    fs::read_to_string(paths::key_file()).ok().and_then(|text| Key::from_text(&text))
}

/// The password store, with the collection where new passwords go.
struct Store {
    bus: Connection,
    session: OwnedObjectPath,
    collection: OwnedObjectPath,
}

/// A password on its way over the bus.
#[derive(Debug, Serialize, Deserialize, Type)]
struct Secret {
    session: OwnedObjectPath,
    parameters: Vec<u8>,
    value: Vec<u8>,
    content_type: String,
}

impl Store {
    /// `None` if this desktop has no store, or one where nothing can be kept.
    async fn open() -> Result<Option<Store>> {
        let Ok(bus) = Connection::session().await else { return Ok(None) };
        // the bus belongs to the user alone, so the key needs no further protection on it
        let opened = call::<(OwnedValue, OwnedObjectPath)>(&bus, &ROOT, SERVICE, "OpenSession", &("plain", Value::from(""))).await;
        let (_, session) = match opened {
            Err(zbus::Error::MethodError(name, ..)) if is_absent(&name) => return Ok(None),
            opened => opened?,
        };
        let collection: OwnedObjectPath = call(&bus, &ROOT, SERVICE, "ReadAlias", &"default").await?;
        Ok((collection.as_str() != NOTHING).then_some(Store { bus, session, collection }))
    }

    async fn key(&self, ask: bool, may_create: bool) -> Result<Option<Key>> {
        self.unlock(&self.collection, ask).await?;
        for item in self.items().await? {
            self.unlock(&item, ask).await?;
            let (secret,): (Secret,) = call(&self.bus, &item, ITEM, "GetSecret", &self.session).await?;
            if let Some(key) = str::from_utf8(&secret.value).ok().and_then(Key::from_text) {
                return Ok(Some(key));
            }
        }
        // the desktop may have got its store after the first start
        let key = match key_in_file() {
            Some(key) => key,
            None if may_create => Key::random()?,
            None => return Ok(None),
        };
        self.keep(&key).await?;
        files::erase(&paths::key_file())?;
        Ok(Some(key))
    }

    async fn keep(&self, key: &Key) -> Result<()> {
        let about = HashMap::from([
            ("org.freedesktop.Secret.Item.Label", Value::from("Jirlee Lab")),
            ("org.freedesktop.Secret.Item.Attributes", Value::from(attributes())),
        ]);
        let secret = Secret { session: self.session.clone(), parameters: Vec::new(), value: key.to_text().into_bytes(), content_type: "text/plain".into() };
        let (_, prompt): (OwnedObjectPath, OwnedObjectPath) = call(&self.bus, &self.collection, COLLECTION, "CreateItem", &(about, secret, true)).await?;
        self.answer(&prompt).await
    }

    async fn forget(&self) -> Result<()> {
        for item in self.items().await? {
            let prompt: OwnedObjectPath = call(&self.bus, &item, ITEM, "Delete", &()).await?;
            self.answer(&prompt).await?;
        }
        Ok(())
    }

    /// What this app keeps there. It should be one or none.
    async fn items(&self) -> Result<Vec<OwnedObjectPath>> {
        let (mut open, locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) = call(&self.bus, &ROOT, SERVICE, "SearchItems", &attributes()).await?;
        open.extend(locked);
        Ok(open)
    }

    /// Opens a collection or an item that is locked, if the user may be asked for the password.
    async fn unlock(&self, object: &OwnedObjectPath, ask: bool) -> Result<()> {
        let interface = if *object == self.collection { COLLECTION } else { ITEM };
        let locked: OwnedValue = call(&self.bus, object, "org.freedesktop.DBus.Properties", "Get", &(interface, "Locked")).await?;
        if !bool::try_from(locked).unwrap_or_default() {
            return Ok(());
        }
        if !ask {
            return Err(Error::PasswordStoreLocked);
        }
        let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) = call(&self.bus, &ROOT, SERVICE, "Unlock", &vec![object]).await?;
        self.answer(&prompt).await
    }

    /// Lets the desktop ask the user, if it wants to, and waits for the answer.
    async fn answer(&self, prompt: &OwnedObjectPath) -> Result<()> {
        if prompt.as_str() == NOTHING {
            return Ok(());
        }
        let question = zbus::Proxy::new(&self.bus, STORE, prompt, PROMPT).await?;
        let mut answers = question.receive_signal("Completed").await?;
        question.call::<_, _, ()>("Prompt", &"").await?;
        let answer = answers.next().await.ok_or(Error::PasswordStoreLocked)?;
        let (dismissed, _): (bool, OwnedValue) = answer.body().deserialize()?;
        if dismissed { Err(Error::PasswordStoreLocked) } else { Ok(()) }
    }
}

fn attributes() -> HashMap<&'static str, &'static str> {
    HashMap::from([("xdg:schema", APP_ID), ("use", "history")])
}

/// Whether an error says that nobody has this name on the bus, and nobody can be started for it.
fn is_absent(error: &str) -> bool {
    error.starts_with("org.freedesktop.DBus.Error.Spawn.")
        || matches!(error, "org.freedesktop.DBus.Error.ServiceUnknown" | "org.freedesktop.DBus.Error.NameHasNoOwner")
}

async fn call<R>(bus: &Connection, object: &ObjectPath<'_>, interface: &str, method: &str, arguments: &(impl Serialize + DynamicType)) -> zbus::Result<R>
where
    R: for<'d> Deserialize<'d> + Type,
{
    bus.call_method(Some(STORE), object, Some(interface), method, arguments).await?.body().deserialize()
}
