use anyhow::Result;
use axum::{
    Extension,
    routing::{Router, get, post},
};
use chrono::{DateTime, Duration, Utc};
use clap::Parser;
use lazy_static::lazy_static;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::{fs::File, io::Read};
use thiserror::Error;

mod handlers;
use handlers::*;

#[derive(Debug, Parser)]
#[command(version, about, long_about=None)]
struct Cli {
    /// config file
    #[arg(short, long, default_value = "./config.toml")]
    config: String,
}

#[derive(Debug, Deserialize)]
pub struct Config {
    pub port: u32,
    pub db_path: String,
    pub appid: String,
    pub appsecret: String,
}

pub fn read_from_toml(f: &str) -> Result<Config> {
    let mut file = File::open(f)?;
    let mut s = String::new();
    file.read_to_string(&mut s)?;
    let config: Config = toml::from_str(&s)?;
    Ok(config)
}

// 自定义错误类型
#[derive(Error, Debug)]
pub enum WechatError {
    #[error("HTTP 请求错误: {0}")]
    ReqwestError(#[from] reqwest::Error),
    #[error("JSON 解析错误: {0}")]
    JsonError(#[from] serde_json::Error),
    #[error("微信接口返回错误: errcode={0}, errmsg={1}")]
    ApiError(i32, String),
    #[error("Token 缓存为空")]
    TokenCacheEmpty,
}

// 微信 AccessToken 响应结构体
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
struct AccessTokenResponse {
    access_token: Option<String>,
    expires_in: Option<i64>, // 有效期（秒），默认7200
    errcode: Option<i32>,    // 错误码（成功时为0或不存在）
    errmsg: Option<String>,  // 错误信息
}

// 微信配置结构体
#[derive(Debug, Clone)]
struct WechatConfig {
    appid: String,
    appsecret: String,
}

// 缓存的 Token 信息
#[derive(Debug, Clone)]
struct CachedToken {
    token: String,
    expires_at: DateTime<Utc>, // 过期时间
}

// 全局 Token 缓存（单例）
lazy_static! {
    static ref TOKEN_CACHE: Mutex<Option<CachedToken>> = Mutex::new(None);
    // 微信公众号配置（建议从环境变量/配置文件读取，不要硬编码）
    static ref WECHAT_CONFIG: Mutex<WechatConfig> = Mutex::new(WechatConfig {
        appid: "".to_string(),
        appsecret: "".to_string(),
    });
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let cfg = Arc::new(read_from_toml(&cli.config)?);
    get_access_token::update_wechat_config(cfg.appid.clone(), cfg.appsecret.clone());
    get_access_token::get_access_token().await?;
    let app = Router::new()
        .route("/", get(async || "hello, drone msg data!".to_string()))
        .route(
            "/get_access_token",
            get(get_access_token::GetAccessToken::handle_get),
        )
        .route("/send_message", post(send_msg::SendMsg::handle_post))
        // .route("/stop", post(stop_drone::StopDrone::handle_post))
        .layer(Extension(Arc::clone(&cfg)));
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", cfg.port)).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
