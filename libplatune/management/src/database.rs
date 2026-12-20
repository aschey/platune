use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use log::LevelFilter;
use regex::Regex;
use rust_embed::RustEmbed;
use slite::{Connection, Migrator};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode};
use sqlx::{ConnectOptions, Pool, Sqlite, SqlitePool};
use tokio::sync::Mutex;
use tracing::info;
use uuid::Uuid;

use crate::db_error::DbError;
use crate::entry_type::EntryType;
use crate::path_util::PathMut;
use crate::search::search_engine::SearchEngine;
use crate::search::search_options::SearchOptions;
use crate::search::search_result::SearchResult;
use crate::sync::progress_stream::ProgressStream;
use crate::sync::sync_controller::SyncController;

#[derive(RustEmbed)]
#[folder = "db/schema"]
struct Schema;

#[derive(Clone)]
pub struct Database {
    write_pool: Pool<Sqlite>,
    read_pool: Pool<Sqlite>,
    search_engine: SearchEngine,
    sync_controller: Arc<Mutex<SyncController>>,
}

#[derive(Debug, sqlx::FromRow)]
pub struct LookupEntry {
    pub artist: String,
    pub album_artist: String,
    pub album: String,
    pub song: String,
    pub path: String,
    pub track_number: i64,
    pub duration_millis: i64,
}

#[derive(Debug, sqlx::FromRow)]
pub struct Album {
    pub album: String,
    pub album_id: i64,
    pub album_artist: String,
    pub album_artist_id: i64,
}

#[derive(Debug)]
pub struct Entity {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, sqlx::FromRow)]
pub struct DeletedEntry {
    pub song_id: i64,
    pub song_path: String,
}

impl PathMut for DeletedEntry {
    fn get_path(&self) -> String {
        self.song_path.to_owned()
    }

    fn update_path(&mut self, path: String) {
        self.song_path = path
    }
}

impl Database {
    pub async fn connect(path: impl AsRef<Path>, create_if_missing: bool) -> Result<Self, DbError> {
        // Per https://github.com/launchbadge/sqlx/issues/451#issuecomment-649866619,
        // it is recommended to use a separate reader and writer pool.
        // The writer pool should have 1 connection to avoid db locks and the reader pool should set
        // readonly=true
        let reader_opts = unsafe {
            SqliteConnectOptions::new()
                .filename(path.as_ref())
                .create_if_missing(create_if_missing)
                .read_only(true)
                .journal_mode(SqliteJournalMode::Wal)
                .log_statements(LevelFilter::Debug)
                .log_slow_statements(LevelFilter::Info, Duration::from_secs(1))
                .extension(Self::get_spellfix_lib())
        };

        let writer_opts = unsafe {
            SqliteConnectOptions::new()
                .filename(path.as_ref())
                .create_if_missing(create_if_missing)
                .journal_mode(SqliteJournalMode::Wal)
                .log_statements(LevelFilter::Debug)
                .log_slow_statements(LevelFilter::Info, Duration::from_secs(1))
                .extension(Self::get_spellfix_lib())
        };

        let write_pool = sqlx::pool::PoolOptions::new()
            .max_connections(1)
            .connect_with(writer_opts)
            .await
            .map_err(|e| DbError::DbError(format!("{e:?}")))?;

        let read_pool = SqlitePool::connect_with(reader_opts.clone())
            .await
            .map_err(|e| DbError::DbError(format!("{e:?}")))?;

        Ok(Self {
            search_engine: SearchEngine::new(read_pool.clone()),
            sync_controller: Arc::new(Mutex::new(SyncController::new(write_pool.clone()))),
            read_pool,
            write_pool,
        })
    }

    pub async fn connect_in_memory() -> Result<Self, DbError> {
        let opts = unsafe {
            SqliteConnectOptions::from_str(":memory:")
                .unwrap()
                .log_statements(LevelFilter::Debug)
                .log_slow_statements(LevelFilter::Info, Duration::from_secs(1))
                .extension(Self::get_spellfix_lib())
        };

        let pool = SqlitePool::connect_with(opts).await.unwrap();

        Ok(Self {
            search_engine: SearchEngine::new(pool.clone()),
            sync_controller: Arc::new(Mutex::new(SyncController::new(pool.clone()))),
            read_pool: pool.clone(),
            write_pool: pool,
        })
    }

    fn get_spellfix_lib() -> String {
        match std::env::var("SPELLFIX_LIB") {
            Ok(res) => res,
            #[cfg(target_os = "linux")]
            Err(_) => "./assets/linux/spellfix.o".to_owned(),
            #[cfg(target_os = "windows")]
            Err(_) => "./assets/windows/spellfix.dll".to_owned(),
            #[cfg(target_os = "macos")]
            Err(_) => "./assets/mac/spellfix.dylib".to_owned(),
        }
    }

    pub async fn sync_database(&self) -> Result<(), DbError> {
        info!("Starting database sync");
        let mut paths: Vec<_> = Schema::iter()
            .map(|f| PathBuf::from(f.to_string()))
            .collect();

        paths.sort_by(|a, b| {
            let a_seq = slite::get_sequence(a);
            let b_seq = slite::get_sequence(b);
            a_seq.cmp(&b_seq)
        });

        let schemas: Vec<_> = paths
            .into_iter()
            .map(|f| {
                String::from_utf8(Schema::get(&f.to_string_lossy()).unwrap().data.to_vec()).unwrap()
            })
            .collect();

        let mut conn = self
            .write_pool
            .acquire()
            .await
            .map_err(|e| DbError::MigrateError(e.to_string()))?;
        let mut handle = conn
            .lock_handle()
            .await
            .map_err(|e| DbError::MigrateError(e.to_string()))?;
        let conn = unsafe {
            Connection::from_handle(handle.as_raw_handle().as_ptr())
                .map_err(|e| DbError::MigrateError(e.to_string()))?
        };

        let migrator = Migrator::new(
            &schemas,
            conn,
            slite::Config {
                extensions: vec![PathBuf::from(Self::get_spellfix_lib())],
                ignore: Some(Regex::new("(search_spellfix_vocab.*)|(search_index_.*)").unwrap()),
                ..Default::default()
            },
            slite::Options {
                allow_deletions: true,
                dry_run: false,
            },
        )
        .map_err(|e| DbError::MigrateError(e.to_string()))?;
        migrator
            .migrate()
            .map_err(|e| DbError::MigrateError(e.to_string()))?;
        info!("Finished database sync");

        Ok(())
    }

    // TODO: make sure this gets called on shutdown
    pub async fn close(&self) {
        self.write_pool.close().await;
        self.read_pool.close().await;
    }

    pub(crate) async fn search(
        &self,
        query: &str,
        options: SearchOptions<'_>,
    ) -> Result<Vec<SearchResult>, DbError> {
        self.search_engine.search(query, options).await
    }

    pub(crate) async fn sync(
        &mut self,
        folders: Vec<String>,
        mount: Option<String>,
        finished_callback: Pin<Box<dyn Future<Output = ()> + Send>>,
    ) -> ProgressStream {
        let search_engine = self.search_engine.clone();
        self.sync_controller
            .lock()
            .await
            .sync(
                folders,
                mount,
                Box::pin(async move {
                    search_engine.clear_cache();
                    finished_callback.await;
                }),
            )
            .await
    }

    pub(crate) async fn rename_path(&self, from: &str, to: &str) -> Result<(), DbError> {
        // Update could cause duplicate paths so just ignore if that happens.
        // Only replace the path prefix so we don't touch paths that merely contain the old path,
        // i.e. renaming Rock/song.mp3 shouldn't rename Classic Rock/song.mp3
        sqlx::query!(
            "
            UPDATE OR IGNORE song
            set song_path = $2 || SUBSTR(song_path, LENGTH($1) + 1)
            WHERE SUBSTR(song_path, 1, LENGTH($1)) = $1
            ",
            from,
            to
        )
        .execute(&self.write_pool)
        .await
        .map_err(|e| DbError::DbError(format!("{e:?}")))?;

        Ok(())
    }

    pub(crate) async fn lookup(
        &self,
        correlation_ids: Vec<i64>,
        entry_type: EntryType,
    ) -> Result<Vec<LookupEntry>, DbError> {
        match entry_type {
            EntryType::Album => self.all_by_albums(correlation_ids).await,
            EntryType::Song => self.all_by_ids(correlation_ids).await,
            EntryType::Artist => self.all_by_artists(correlation_ids).await,
        }
    }

    pub(crate) async fn get_song_by_path(
        &self,
        path: String,
    ) -> Result<Option<LookupEntry>, DbError> {
        sqlx::query_as!(
            LookupEntry,
            "
            SELECT ar.artist_name artist, s.song_title song, s.song_path path, s.duration \
             duration_millis,
            al.album_name album, aa.artist_name album_artist, s.track_number track_number
            FROM song s
            INNER JOIN artist ar ON ar.artist_id = s.artist_id
            INNER JOIN album al ON al.album_id = s.album_id
            INNER JOIN artist aa ON aa.artist_id = al.artist_id
            WHERE s.song_path = ?
            ORDER BY aa.artist_id, al.album_id, s.disc_number, s.track_number;
            ",
            path
        )
        .fetch_optional(&self.read_pool)
        .await
        .map_err(|e| DbError::DbError(format!("{e:?}")))
    }

    async fn all_by_artists(&self, artist_ids: Vec<i64>) -> Result<Vec<LookupEntry>, DbError> {
        sqlx::query_as!(
            LookupEntry,
            "
            SELECT ar.artist_name artist, s.song_title song, s.song_path path, s.duration \
             duration_millis,
            al.album_name album, aa.artist_name album_artist, s.track_number track_number
            FROM artist ar
            INNER JOIN song s ON s.artist_id = ar.artist_id
            INNER JOIN album al ON al.album_id = s.album_id
            INNER JOIN artist aa ON aa.artist_id = al.artist_id
            WHERE ar.artist_id = $1 OR aa.artist_id = $1
            ORDER BY aa.artist_id, al.album_id, s.disc_number, s.track_number;
            ",
            artist_ids[0]
        )
        .fetch_all(&self.read_pool)
        .await
        .map_err(|e| DbError::DbError(format!("{e:?}")))
    }

    async fn all_by_albums(&self, album_ids: Vec<i64>) -> Result<Vec<LookupEntry>, DbError> {
        sqlx::query_as!(
            LookupEntry,
            "
            SELECT ar.artist_name artist, s.song_title song, s.song_path path, s.duration \
             duration_millis,
            al.album_name album, aa.artist_name album_artist, s.track_number track_number
            FROM album al
            INNER JOIN artist aa ON aa.artist_id = al.artist_id
            INNER JOIN song s ON s.album_id = al.album_id
            INNER JOIN artist ar ON ar.artist_id = s.artist_id
            WHERE al.album_id = ?
            ORDER BY aa.artist_id, al.album_id, s.disc_number, s.track_number;
            ",
            album_ids[0]
        )
        .fetch_all(&self.read_pool)
        .await
        .map_err(|e| DbError::DbError(format!("{e:?}")))
    }

    async fn all_by_ids(&self, song_ids: Vec<i64>) -> Result<Vec<LookupEntry>, DbError> {
        sqlx::query_as!(
            LookupEntry,
            "
            SELECT ar.artist_name artist, s.song_title song, s.song_path path, s.duration \
             duration_millis,
            al.album_name album, aa.artist_name album_artist, s.track_number track_number
            FROM song s
            INNER JOIN artist ar ON ar.artist_id = s.artist_id
            INNER JOIN album al ON al.album_id = s.album_id
            INNER JOIN artist aa ON aa.artist_id = al.artist_id
            WHERE s.song_id = ?
            ORDER BY aa.artist_id, al.album_id, s.disc_number, s.track_number;
            ",
            song_ids[0]
        )
        .fetch_all(&self.read_pool)
        .await
        .map_err(|e| DbError::DbError(format!("{e:?}")))
    }

    pub async fn albums_by_album_artists(
        &self,
        artist_ids: Vec<i64>,
    ) -> Result<Vec<Album>, DbError> {
        sqlx::query_as!(
            Album,
            r#"
            SELECT al.album_name album, al.album_id as "album_id!", aa.artist_name album_artist,
                aa.artist_id as "album_artist_id!"
            FROM album al
            INNER JOIN artist aa ON aa.artist_id = al.artist_id
            WHERE aa.artist_id = ?
            "#,
            artist_ids[0]
        )
        .fetch_all(&self.read_pool)
        .await
        .map_err(|e| DbError::DbError(format!("{e:?}")))
    }

    pub(crate) async fn get_deleted_songs(&self) -> Result<Vec<DeletedEntry>, DbError> {
        sqlx::query_as!(
            DeletedEntry,
            "
            SELECT ds.song_id, song_path FROM deleted_song ds
            INNER JOIN song s ON s.song_id = ds.song_id;
            "
        )
        .fetch_all(&self.read_pool)
        .await
        .map_err(|e| DbError::DbError(format!("{e:?}")))
    }

    pub(crate) async fn delete_tracks(&self, ids: Vec<i64>) -> Result<(), DbError> {
        let mut tran = self
            .write_pool
            .begin()
            .await
            .map_err(|e| DbError::DbError(format!("{e:?}")))?;
        for id in ids {
            sqlx::query!("DELETE FROM deleted_song WHERE song_id = ?;", id)
                .execute(&mut *tran)
                .await
                .map_err(|e| DbError::DbError(format!("{e:?}")))?;

            sqlx::query!("DELETE FROM song WHERE song_id = ?;", id)
                .execute(&mut *tran)
                .await
                .map_err(|e| DbError::DbError(format!("{e:?}")))?;
        }

        tran.commit()
            .await
            .map_err(|e| DbError::DbError(format!("{e:?}")))
    }

    pub(crate) async fn add_folders(&self, paths: Vec<String>) -> Result<(), DbError> {
        let mut tran = self
            .write_pool
            .begin()
            .await
            .map_err(|e| DbError::DbError(format!("{e:?}")))?;
        for path in paths {
            sqlx::query!("INSERT OR IGNORE INTO folder(folder_path) VALUES(?);", path)
                .execute(&mut *tran)
                .await
                .map_err(|e| DbError::DbError(format!("{e:?}")))?;
        }
        tran.commit()
            .await
            .map_err(|e| DbError::DbError(format!("{e:?}")))
    }

    pub(crate) async fn update_folder(
        &self,
        old_path: &str,
        new_path: &str,
    ) -> Result<(), DbError> {
        sqlx::query!(
            "UPDATE folder SET folder_path = ? WHERE folder_path = ?;",
            new_path,
            old_path
        )
        .execute(&self.write_pool)
        .await
        .map_err(|e| DbError::DbError(format!("{e:?}")))?;

        Ok(())
    }

    pub(crate) async fn get_all_folders(&self) -> Result<Vec<String>, DbError> {
        Ok(sqlx::query!("SELECT folder_path FROM folder;")
            .fetch_all(&self.read_pool)
            .await
            .map_err(|e| DbError::DbError(format!("{e:?}")))?
            .into_iter()
            .map(|r| r.folder_path)
            .collect())
    }

    pub(crate) async fn get_mount(&self, mount_uuid: Uuid) -> Option<String> {
        let mount_uuid = mount_uuid.to_string();
        match sqlx::query!(
            "SELECT mount_path FROM mount WHERE mount_uuid = ?;",
            mount_uuid
        )
        .fetch_one(&self.read_pool)
        .await
        {
            Ok(res) => Some(res.mount_path),
            Err(_) => None,
        }
    }

    pub(crate) async fn add_mount(&self, path: &str) -> Result<Uuid, DbError> {
        let new_id = Uuid::new_v4().to_string();
        sqlx::query!(
            r"INSERT OR IGNORE INTO mount(mount_uuid, mount_path) VALUES(?, ?);",
            new_id,
            path
        )
        .execute(&self.write_pool)
        .await
        .map_err(|e| DbError::DbError(format!("{e:?}")))?;

        let res = sqlx::query!(r"SELECT mount_uuid FROM mount WHERE mount_path = ?;", path)
            .fetch_one(&self.read_pool)
            .await
            .map_err(|e| DbError::DbError(format!("{e:?}")))?;

        Ok(Uuid::from_str(&res.mount_uuid).unwrap())
    }

    pub(crate) async fn update_mount(&self, mount_uuid: Uuid, path: &str) -> Result<u64, DbError> {
        let mount_uuid = mount_uuid.to_string();
        let res = sqlx::query!(
            "UPDATE mount SET mount_path = ? WHERE mount_uuid = ?;",
            path,
            mount_uuid
        )
        .execute(&self.write_pool)
        .await
        .map_err(|e| DbError::DbError(format!("{e:?}")))?;

        Ok(res.rows_affected())
    }
}
