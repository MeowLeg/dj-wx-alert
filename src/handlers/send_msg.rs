use super::*;

// 客服消息（文本类型）请求体
#[derive(Debug, Serialize)]
struct WechatTextMsg {
    #[serde(rename = "touser")]
    openid: String, // 接收用户的 OpenID
    #[serde(rename = "msgtype")]
    msg_type: String, // 消息类型（text/image/link 等）
    text: TextContent, // 文本消息内容
}

#[derive(Debug, Serialize)]
struct TextContent {
    content: String, // 消息文本内容
}

/// 发送微信服务号文本消息
async fn send_wechat_text_msg(access_token: &str, openid: &str, content: &str) -> Result<()> {
    // 构造请求体
    let msg = WechatTextMsg {
        openid: openid.to_string(),
        msg_type: "text".to_string(),
        text: TextContent {
            content: content.to_string(),
        },
    };

    // 构造请求 URL
    let url = format!(
        "https://api.weixin.qq.com/cgi-bin/message/custom/send?access_token={}",
        access_token
    );

    // 发送 POST 请求
    let cli = reqwest::Client::new();
    let resp = cli.post(&url).json(&msg).send().await?;

    // 检查响应结果
    match resp.status() {
        reqwest::StatusCode::OK => {
            let resp_json: serde_json::Value = resp.json().await?;
            if resp_json["errcode"].as_i64() == Some(0) {
                Ok(())
            } else {
                Err(anyhow::anyhow!(
                    resp_json["errmsg"]
                        .as_str()
                        .unwrap_or("Unknown error")
                        .to_string()
                ))
            }
        }
        other => Err(anyhow::anyhow!(
            "请求返回非成功状态码，URL: {}, 状态码: {}",
            url,
            other
        )),
    }
}

// web hadnler

pub struct SendMsg;

#[derive(Debug, Deserialize, Serialize)]
pub struct SendMsgRequest {
    pub openid: String,
    pub content: String,
}

impl ExecSql<SendMsgRequest> for SendMsg {
    async fn handle_post(
        _cfg: Extension<Arc<Config>>,
        parameters: Result<Json<SendMsgRequest>, JsonRejection>,
    ) -> Result<Json<Value>, WebErr> {
        let Json(prms) = parameters?;
        let access_token = get_access_token::get_access_token().await?;
        send_wechat_text_msg(&access_token, &prms.openid, &prms.content).await?;
        Ok(Json(
            json!({ "msg": "success", "success": true, "data": null }),
        ))
    }
}
