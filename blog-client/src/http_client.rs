use reqwest::{Client, StatusCode};
use serde_json::json;

use crate::{error::BlogClientError, AuthResponse, ListPostsResponse, Post};

#[derive(Clone)]
pub struct HttpClient {
    base_url: String,
    client: Client,
}

impl HttpClient {
    pub fn new(base_url: String) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_owned(),
            client: Client::new(),
        }
    }

    async fn map_error(resp: reqwest::Response) -> BlogClientError {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();

        match status {
            StatusCode::NOT_FOUND => BlogClientError::NotFound,
            StatusCode::UNAUTHORIZED => BlogClientError::Unauthorized,
            StatusCode::FORBIDDEN => BlogClientError::Forbidden,
            StatusCode::BAD_REQUEST | StatusCode::CONFLICT => BlogClientError::InvalidRequest(text),
            _ => BlogClientError::InvalidRequest(format!("HTTP {}: {}", status, text)),
        }
    }

    pub async fn register(
        &self,
        username: &str,
        email: &str,
        password: &str,
    ) -> Result<AuthResponse, BlogClientError> {
        let resp = self
            .client
            .post(format!("{}/api/auth/register", self.base_url))
            .json(&json!({
                "username": username,
                "email": email,
                "password": password,
            }))
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(Self::map_error(resp).await);
        }

        Ok(resp.json().await?)
    }

    pub async fn login(
        &self,
        username: &str,
        password: &str,
    ) -> Result<AuthResponse, BlogClientError> {
        let resp = self
            .client
            .post(format!("{}/api/auth/login", self.base_url))
            .json(&json!({
                "username": username,
                "password": password,
            }))
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(Self::map_error(resp).await);
        }

        Ok(resp.json().await?)
    }

    pub async fn create_post(
        &self,
        token: &str,
        title: &str,
        content: &str,
    ) -> Result<Post, BlogClientError> {
        let resp = self
            .client
            .post(format!("{}/api/posts", self.base_url))
            .bearer_auth(token)
            .json(&json!({
                "title": title,
                "content": content,
            }))
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(Self::map_error(resp).await);
        }

        Ok(resp.json().await?)
    }

    pub async fn get_post(&self, id: i64) -> Result<Post, BlogClientError> {
        let resp = self
            .client
            .get(format!("{}/api/posts/{}", self.base_url, id))
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(Self::map_error(resp).await);
        }

        Ok(resp.json().await?)
    }

    pub async fn update_post(
        &self,
        token: &str,
        id: i64,
        title: &str,
        content: &str,
    ) -> Result<Post, BlogClientError> {
        let resp = self
            .client
            .put(format!("{}/api/posts/{}", self.base_url, id))
            .bearer_auth(token)
            .json(&json!({
                "title": title,
                "content": content,
            }))
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(Self::map_error(resp).await);
        }

        Ok(resp.json().await?)
    }

    pub async fn delete_post(&self, token: &str, id: i64) -> Result<(), BlogClientError> {
        let resp = self
            .client
            .delete(format!("{}/api/posts/{}", self.base_url, id))
            .bearer_auth(token)
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(Self::map_error(resp).await);
        }

        Ok(())
    }

    pub async fn list_posts(
        &self,
        limit: i64,
        offset: i64,
    ) -> Result<ListPostsResponse, BlogClientError> {
        let resp = self
            .client
            .get(format!("{}/api/posts", self.base_url))
            .query(&[("limit", limit), ("offset", offset)])
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(Self::map_error(resp).await);
        }

        Ok(resp.json().await?)
    }
}
