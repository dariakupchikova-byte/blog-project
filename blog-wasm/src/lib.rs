use gloo_net::http::Request;
use serde::{Deserialize, Serialize};
use serde_json::json;
use wasm_bindgen::prelude::*;

const TOKEN_KEY: &str = "blog_token";
const USER_ID_KEY: &str = "blog_user_id";
const DEFAULT_API_URL: &str = "http://127.0.0.1:8080";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub email: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthResponse {
    pub token: String,
    pub user: User,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Post {
    pub id: i64,
    pub title: String,
    pub content: String,
    pub author_id: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListPostsResponse {
    pub posts: Vec<Post>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

fn js_err(msg: impl ToString) -> JsValue {
    JsValue::from_str(&msg.to_string())
}

fn storage() -> Result<web_sys::Storage, JsValue> {
    let window = web_sys::window().ok_or_else(|| js_err("window is unavailable"))?;
    window
        .local_storage()?
        .ok_or_else(|| js_err("localStorage is unavailable"))
}

pub fn save_token_to_storage(token: &str) -> Result<(), JsValue> {
    storage()?.set_item(TOKEN_KEY, token)
}

pub fn get_token_from_storage() -> Option<String> {
    storage()
        .ok()
        .and_then(|s| s.get_item(TOKEN_KEY).ok().flatten())
        .filter(|t| !t.is_empty())
}

fn save_user_id(user_id: i64) -> Result<(), JsValue> {
    storage()?.set_item(USER_ID_KEY, &user_id.to_string())
}

fn get_user_id() -> Option<i64> {
    storage()
        .ok()
        .and_then(|s| s.get_item(USER_ID_KEY).ok().flatten())
        .and_then(|v| v.parse().ok())
}

fn clear_storage() {
    if let Ok(s) = storage() {
        let _ = s.remove_item(TOKEN_KEY);
        let _ = s.remove_item(USER_ID_KEY);
    }
}

#[wasm_bindgen]
pub struct BlogApp {
    server_url: String,
    token: Option<String>,
    user_id: Option<i64>,
}

#[wasm_bindgen]
impl BlogApp {
    #[wasm_bindgen(constructor)]
    pub fn new(server_url: Option<String>) -> Self {
        let base = server_url
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_API_URL.to_owned());

        Self {
            server_url: base.trim_end_matches('/').to_owned(),
            token: get_token_from_storage(),
            user_id: get_user_id(),
        }
    }

    pub fn is_authenticated(&self) -> bool {
        self.token.is_some()
    }

    pub fn current_user_id(&self) -> Option<i64> {
        self.user_id
    }

    pub fn logout(&mut self) {
        self.token = None;
        self.user_id = None;
        clear_storage();
    }

    pub async fn register(
        &mut self,
        username: String,
        email: String,
        password: String,
    ) -> Result<JsValue, JsValue> {
        if username.trim().is_empty() || email.trim().is_empty() || password.is_empty() {
            return Err(js_err("username, email and password are required"));
        }

        let resp = Request::post(&format!("{}/api/auth/register", self.server_url))
            .json(&json!({
                "username": username.trim(),
                "email": email.trim(),
                "password": password,
            }))
            .map_err(js_err)?
            .send()
            .await
            .map_err(js_err)?;

        if !resp.ok() {
            let err_text = resp.text().await.unwrap_or_else(|_| "registration failed".into());
            return Err(js_err(err_text));
        }

        let auth: AuthResponse = resp.json().await.map_err(js_err)?;
        save_token_to_storage(&auth.token)?;
        save_user_id(auth.user.id)?;
        self.token = Some(auth.token.clone());
        self.user_id = Some(auth.user.id);

        serde_wasm_bindgen::to_value(&auth).map_err(js_err)
    }

    pub async fn login(
        &mut self,
        username: String,
        password: String,
    ) -> Result<JsValue, JsValue> {
        if username.trim().is_empty() || password.is_empty() {
            return Err(js_err("username and password are required"));
        }

        let resp = Request::post(&format!("{}/api/auth/login", self.server_url))
            .json(&json!({
                "username": username.trim(),
                "password": password,
            }))
            .map_err(js_err)?
            .send()
            .await
            .map_err(js_err)?;

        if !resp.ok() {
            let err_text = resp.text().await.unwrap_or_else(|_| "login failed".into());
            return Err(js_err(err_text));
        }

        let auth: AuthResponse = resp.json().await.map_err(js_err)?;
        save_token_to_storage(&auth.token)?;
        save_user_id(auth.user.id)?;
        self.token = Some(auth.token.clone());
        self.user_id = Some(auth.user.id);

        serde_wasm_bindgen::to_value(&auth).map_err(js_err)
    }

    pub async fn load_posts(&self) -> Result<JsValue, JsValue> {
        let resp = Request::get(&format!("{}/api/posts?limit=50&offset=0", self.server_url))
            .send()
            .await
            .map_err(js_err)?;

        if !resp.ok() {
            let err_text = resp.text().await.unwrap_or_else(|_| "failed to load posts".into());
            return Err(js_err(err_text));
        }

        let data: ListPostsResponse = resp.json().await.map_err(js_err)?;
        serde_wasm_bindgen::to_value(&data).map_err(js_err)
    }

    pub async fn create_post(&self, title: String, content: String) -> Result<JsValue, JsValue> {
        let token = self
            .token
            .as_deref()
            .ok_or_else(|| js_err("authentication required"))?;

        if title.trim().is_empty() || content.trim().is_empty() {
            return Err(js_err("title and content must not be empty"));
        }

        let resp = Request::post(&format!("{}/api/posts", self.server_url))
            .header("Authorization", &format!("Bearer {}", token))
            .json(&json!({
                "title": title.trim(),
                "content": content,
            }))
            .map_err(js_err)?
            .send()
            .await
            .map_err(js_err)?;

        if !resp.ok() {
            let err_text = resp.text().await.unwrap_or_else(|_| "failed to create post".into());
            return Err(js_err(err_text));
        }

        let post: Post = resp.json().await.map_err(js_err)?;
        serde_wasm_bindgen::to_value(&post).map_err(js_err)
    }

    pub async fn update_post(
        &self,
        id: i64,
        title: String,
        content: String,
    ) -> Result<JsValue, JsValue> {
        let token = self
            .token
            .as_deref()
            .ok_or_else(|| js_err("authentication required"))?;

        if title.trim().is_empty() || content.trim().is_empty() {
            return Err(js_err("title and content must not be empty"));
        }

        let resp = Request::put(&format!("{}/api/posts/{}", self.server_url, id))
            .header("Authorization", &format!("Bearer {}", token))
            .json(&json!({
                "title": title.trim(),
                "content": content,
            }))
            .map_err(js_err)?
            .send()
            .await
            .map_err(js_err)?;

        if !resp.ok() {
            let err_text = resp.text().await.unwrap_or_else(|_| "failed to update post".into());
            return Err(js_err(err_text));
        }

        let post: Post = resp.json().await.map_err(js_err)?;
        serde_wasm_bindgen::to_value(&post).map_err(js_err)
    }

    pub async fn delete_post(&self, id: i64) -> Result<JsValue, JsValue> {
        let token = self
            .token
            .as_deref()
            .ok_or_else(|| js_err("authentication required"))?;

        let resp = Request::delete(&format!("{}/api/posts/{}", self.server_url, id))
            .header("Authorization", &format!("Bearer {}", token))
            .send()
            .await
            .map_err(js_err)?;

        if !resp.ok() {
            let err_text = resp.text().await.unwrap_or_else(|_| "failed to delete post".into());
            return Err(js_err(err_text));
        }

        Ok(JsValue::TRUE)
    }
}

