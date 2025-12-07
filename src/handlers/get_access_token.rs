use super::*;
use reqwest::Client;

async fn refresh_access_token() -> Result<String, WechatError> {
    let config = { WECHAT_CONFIG.lock().clone() };
    let client = Client::new();

    // 调用微信接口
    let response = client
        .get("https://api.weixin.qq.com/cgi-bin/token")
        .query(&[
            ("grant_type", "client_credential"),
            ("appid", &config.appid),
            ("secret", &config.appsecret),
        ])
        .send()
        .await?
        .json::<AccessTokenResponse>()
        .await?;

    // 处理错误响应
    if let Some(errcode) = response.errcode {
        if errcode != 0 {
            return Err(WechatError::ApiError(
                errcode,
                response.errmsg.unwrap_or_else(|| "未知错误".to_string()),
            ));
        }
    }

    // 提取 Token 并计算过期时间
    let token = response
        .access_token
        .ok_or_else(|| WechatError::TokenCacheEmpty)?;
    let expires_in = response.expires_in.unwrap_or(7200);
    let expires_at = Utc::now() + Duration::seconds(expires_in);

    // 更新缓存
    {
        let mut cache = TOKEN_CACHE.lock();
        *cache = Some(CachedToken {
            token: token.clone(),
            expires_at,
        });
    }

    Ok(token)
}

// 示例：修改公众号配置（运行时更新）
pub fn update_wechat_config(appid: String, appsecret: String) {
    let mut config = WECHAT_CONFIG.lock();
    config.appid = appid;
    config.appsecret = appsecret;
}

/// 获取有效的 AccessToken（优先从缓存取，过期则刷新）
pub async fn get_access_token() -> Result<String, WechatError> {
    // 检查缓存是否有效
    {
        let cache = TOKEN_CACHE.lock();
        if let Some(cached) = &*cache {
            // 提前 60 秒刷新，避免过期
            if cached.expires_at > Utc::now() + Duration::seconds(60) {
                return Ok(cached.token.clone());
            }
        }
    }

    // 缓存失效，刷新 Token
    let new_token = refresh_access_token().await?;
    Ok(new_token)
}

// web handler

pub struct GetAccessToken;

#[derive(Debug, Serialize, Deserialize)]
pub struct GetAccessTokenReq;

#[derive(Debug, Serialize, Deserialize)]
pub struct GetAccessTokenResp {
    token: String,
}

impl ExecSql<GetAccessTokenReq> for GetAccessToken {
    async fn handle_get(
        _cfg: Extension<Arc<Config>>,
        _req: Option<Query<GetAccessTokenReq>>,
    ) -> Result<Json<Value>, WebErr> {
        let token = get_access_token().await?;
        Ok(Json(
            json!({ "msg": "success", "success": true, "data": token }),
        ))
    }
}
