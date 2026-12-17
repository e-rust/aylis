//! Quem pode chamar a API: um `users.json` com a marca de cada senha, nunca a senha.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use aylis::api::{hash_password, verify_password};
use serde::{Deserialize, Serialize};

use crate::storage::{hex, random};

/// As permissões que existem (as das rotas e a `anexos.administrar`, conferida no código).
pub const PERMISSIONS: [&str; 4] = ["anexos.ler", "anexos.enviar", "anexos.administrar", "usuarios.gravar"];
/// O usuário que nasce com o programa.
pub const ADMIN: &str = "admin";
const FIRST_ACCESS: &str = "first-access.txt";

#[derive(Clone, Serialize, Deserialize)]
pub struct Account {
    password: String,
    pub permissions: Vec<String>,
}

impl Account {
    fn new(password: &str, permissions: Vec<String>) -> io::Result<Self> {
        Ok(Self { password: hash_password(password).map_err(|e| io::Error::other(e.to_string()))?, permissions })
    }
}

pub struct Accounts {
    dir: PathBuf,
    users: RwLock<BTreeMap<String, Account>>,
}

impl Accounts {
    /// Na primeira vez, cria o `admin` com uma senha sorteada, gravada no `first-access.txt` até ser
    /// trocada.
    pub fn open(dir: &Path) -> io::Result<Self> {
        let path = dir.join("users.json");
        let found = path.exists();
        let users = if found { serde_json::from_slice(&fs::read(&path)?)? } else { BTreeMap::new() };
        let accounts = Self { dir: dir.into(), users: RwLock::new(users) };
        if !found {
            let password = hex(&random::<12>()?);
            fs::write(dir.join(FIRST_ACCESS), format!("usuário: {ADMIN}\nsenha: {password}\n\nTroque a senha (PUT /api/conta/senha), e este arquivo some.\n"))?;
            accounts.add(ADMIN, &password, PERMISSIONS.map(String::from).into())?;
        }
        Ok(accounts)
    }

    /// A conta, se a senha confere.
    pub fn check(&self, user: &str, password: &str) -> Option<Account> {
        let found = self.users.read().unwrap_or_else(|e| e.into_inner()).get(user).cloned();
        // Sem o usuário, a conta é feita do mesmo jeito: a demora não conta quais existem.
        let right = verify_password(password, found.as_ref().map(|a| a.password.as_str()));
        found.filter(|_| right)
    }

    pub fn list(&self) -> Vec<(String, Vec<String>)> {
        self.users.read().unwrap_or_else(|e| e.into_inner()).iter().map(|(n, a)| (n.clone(), a.permissions.clone())).collect()
    }

    /// `false`: já existe um com esse nome.
    pub fn add(&self, user: &str, password: &str, permissions: Vec<String>) -> io::Result<bool> {
        let account = Account::new(password, permissions)?;
        self.change(|users| {
            let free = !users.contains_key(user);
            if free {
                users.insert(user.into(), account);
            }
            free
        })
    }

    pub fn set_password(&self, user: &str, password: &str) -> io::Result<()> {
        let new = Account::new(password, Vec::new())?;
        self.change(|users| {
            if let Some(a) = users.get_mut(user) {
                a.password = new.password;
            }
        })?;
        if user == ADMIN
            && let Err(e) = fs::remove_file(self.dir.join(FIRST_ACCESS))
            && e.kind() != io::ErrorKind::NotFound
        {
            return Err(e);
        }
        Ok(())
    }

    /// Muda uma cópia, grava e só então troca: uma falha no disco não deixa a memória diferente dele.
    fn change<T>(&self, change: impl FnOnce(&mut BTreeMap<String, Account>) -> T) -> io::Result<T> {
        let mut users = self.users.write().unwrap_or_else(|e| e.into_inner());
        let mut new = users.clone();
        let result = change(&mut new);
        let path = self.dir.join("users.new");
        fs::write(&path, serde_json::to_vec_pretty(&new)?)?;
        fs::rename(path, self.dir.join("users.json"))?;
        *users = new;
        Ok(result)
    }
}
