pub mod error;
pub mod grpc_client;
pub mod http_client;

pub mod blog {
    tonic::include_proto!("blog");
}

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{error::BlogClientError, grpc_client::GrpcClient, http_client::HttpClient};

#[derive(Debug, Clone)]
pub enum Transport {
    Http(String),
    Grpc(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub email: String,
    pub created_at: DateTime<Utc>,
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
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListPostsResponse {
    pub posts: Vec<Post>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

pub struct BlogClient {
    transport: Transport,
    http_client: Option<HttpClient>,
    grpc_client: Option<GrpcClient>,
    token: Option<String>,
}

impl BlogClient {
    pub async fn new(transport: Transport) -> Result<Self, BlogClientError> {
        match &transport {
            Transport::Http(url) => Ok(Self {
                http_client: Some(HttpClient::new(url.clone())),
                grpc_client: None,
                transport,
                token: None,
            }),
            Transport::Grpc(url) => {
                let client = GrpcClient::connect(url.clone()).await?;
                Ok(Self {
                    http_client: None,
                    grpc_client: Some(client),
                    transport,
                    token: None,
                })
            }
        }
    }

    pub fn transport(&self) -> &Transport {
        &self.transport
    }

    pub fn set_token(&mut self, token: Option<String>) {
        self.token = token;
    }

    pub fn get_token(&self) -> Option<&str> {
        self.token.as_deref()
    }

    fn require_token(&self) -> Result<&str, BlogClientError> {
        self.token.as_deref().ok_or(BlogClientError::Unauthorized)
    }

    pub async fn register(
        &mut self,
        username: &str,
        email: &str,
        password: &str,
    ) -> Result<AuthResponse, BlogClientError> {
        let auth = if let Some(http) = &self.http_client {
            http.register(username, email, password).await?
        } else if let Some(grpc) = &mut self.grpc_client {
            grpc.register(username, email, password).await?
        } else {
            return Err(BlogClientError::InvalidRequest("transport not initialized".into()));
        };

        self.token = Some(auth.token.clone());
        Ok(auth)
    }

    pub async fn login(
        &mut self,
        username: &str,
        password: &str,
    ) -> Result<AuthResponse, BlogClientError> {
        let auth = if let Some(http) = &self.http_client {
            http.login(username, password).await?
        } else if let Some(grpc) = &mut self.grpc_client {
            grpc.login(username, password).await?
        } else {
            return Err(BlogClientError::InvalidRequest("transport not initialized".into()));
        };

        self.token = Some(auth.token.clone());
        Ok(auth)
    }

    pub async fn create_post(
        &mut self,
        title: &str,
        content: &str,
    ) -> Result<Post, BlogClientError> {
        let token = self.require_token()?.to_owned();

        if let Some(http) = &self.http_client {
            http.create_post(&token, title, content).await
        } else if let Some(grpc) = &mut self.grpc_client {
            grpc.create_post(&token, title, content).await
        } else {
            Err(BlogClientError::InvalidRequest("transport not initialized".into()))
        }
    }

    pub async fn get_post(&mut self, id: i64) -> Result<Post, BlogClientError> {
        if let Some(http) = &self.http_client {
            http.get_post(id).await
        } else if let Some(grpc) = &mut self.grpc_client {
            grpc.get_post(id).await
        } else {
            Err(BlogClientError::InvalidRequest("transport not initialized".into()))
        }
    }

    pub async fn update_post(
        &mut self,
        id: i64,
        title: &str,
        content: &str,
    ) -> Result<Post, BlogClientError> {
        let token = self.require_token()?.to_owned();

        if let Some(http) = &self.http_client {
            http.update_post(&token, id, title, content).await
        } else if let Some(grpc) = &mut self.grpc_client {
            grpc.update_post(&token, id, title, content).await
        } else {
            Err(BlogClientError::InvalidRequest("transport not initialized".into()))
        }
    }

    pub async fn delete_post(&mut self, id: i64) -> Result<(), BlogClientError> {
        let token = self.require_token()?.to_owned();

        if let Some(http) = &self.http_client {
            http.delete_post(&token, id).await
        } else if let Some(grpc) = &mut self.grpc_client {
            grpc.delete_post(&token, id).await
        } else {
            Err(BlogClientError::InvalidRequest("transport not initialized".into()))
        }
    }

    pub async fn list_posts(
        &mut self,
        limit: i64,
        offset: i64,
    ) -> Result<ListPostsResponse, BlogClientError> {
        if let Some(http) = &self.http_client {
            http.list_posts(limit, offset).await
        } else if let Some(grpc) = &mut self.grpc_client {
            grpc.list_posts(limit, offset).await
        } else {
            Err(BlogClientError::InvalidRequest("transport not initialized".into()))
        }
    }
}
