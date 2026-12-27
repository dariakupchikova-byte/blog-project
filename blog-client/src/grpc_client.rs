use chrono::{DateTime, Utc};
use tonic::{
    metadata::MetadataValue,
    transport::{Channel, Endpoint},
    Code, Request, Status,
};

use crate::{
    blog::{
        blog_service_client::BlogServiceClient, CreatePostRequest, DeletePostRequest,
        GetPostRequest, ListPostsRequest, LoginRequest, Post as ProtoPost, RegisterRequest,
        UpdatePostRequest, User as ProtoUser,
    },
    error::BlogClientError,
    AuthResponse, ListPostsResponse, Post, User,
};

#[derive(Clone)]
pub struct GrpcClient {
    client: BlogServiceClient<Channel>,
}

impl GrpcClient {
    pub async fn connect(endpoint: String) -> Result<Self, BlogClientError> {
        let channel = Endpoint::from_shared(endpoint)?.connect().await?;
        Ok(Self {
            client: BlogServiceClient::new(channel),
        })
    }

    fn map_status(status: Status) -> BlogClientError {
        match status.code() {
            Code::NotFound => BlogClientError::NotFound,
            Code::Unauthenticated => BlogClientError::Unauthorized,
            Code::PermissionDenied => BlogClientError::Forbidden,
            Code::InvalidArgument | Code::AlreadyExists => {
                BlogClientError::InvalidRequest(status.message().to_owned())
            }
            _ => BlogClientError::Grpc(status),
        }
    }

    fn auth_request<T>(payload: T, token: &str) -> Result<Request<T>, BlogClientError> {
        let mut req = Request::new(payload);
        let header: MetadataValue<_> = format!("Bearer {}", token)
            .parse()
            .map_err(|_| BlogClientError::InvalidRequest("invalid token format".into()))?;
        req.metadata_mut().insert("authorization", header);
        Ok(req)
    }

    fn parse_time(raw: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(raw)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now())
    }

    fn map_user(u: ProtoUser) -> User {
        User {
            id: u.id.parse().unwrap_or(0),
            username: u.username,
            email: u.email,
            created_at: Self::parse_time(&u.created_at),
        }
    }

    fn map_post(p: ProtoPost) -> Post {
        Post {
            id: p.id.parse().unwrap_or(0),
            title: p.title,
            content: p.content,
            author_id: p.author_id.parse().unwrap_or(0),
            created_at: Self::parse_time(&p.created_at),
            updated_at: Self::parse_time(&p.updated_at),
        }
    }

    pub async fn register(
        &mut self,
        username: &str,
        email: &str,
        password: &str,
    ) -> Result<AuthResponse, BlogClientError> {
        let resp = self
            .client
            .register(RegisterRequest {
                username: username.to_owned(),
                email: email.to_owned(),
                password: password.to_owned(),
            })
            .await
            .map_err(Self::map_status)?
            .into_inner();

        let user = resp
            .user
            .map(Self::map_user)
            .ok_or_else(|| BlogClientError::InvalidRequest("missing user in response".into()))?;

        Ok(AuthResponse {
            token: resp.access_token,
            user,
        })
    }

    pub async fn login(
        &mut self,
        username: &str,
        password: &str,
    ) -> Result<AuthResponse, BlogClientError> {
        let resp = self
            .client
            .login(LoginRequest {
                username: username.to_owned(),
                password: password.to_owned(),
            })
            .await
            .map_err(Self::map_status)?
            .into_inner();

        let user = resp
            .user
            .map(Self::map_user)
            .ok_or_else(|| BlogClientError::InvalidRequest("missing user in response".into()))?;

        Ok(AuthResponse {
            token: resp.access_token,
            user,
        })
    }

    pub async fn create_post(
        &mut self,
        token: &str,
        title: &str,
        content: &str,
    ) -> Result<Post, BlogClientError> {
        let req = Self::auth_request(
            CreatePostRequest {
                title: title.to_owned(),
                content: content.to_owned(),
            },
            token,
        )?;

        let resp = self
            .client
            .create_post(req)
            .await
            .map_err(Self::map_status)?
            .into_inner();

        resp.post
            .map(Self::map_post)
            .ok_or_else(|| BlogClientError::InvalidRequest("missing post in response".into()))
    }

    pub async fn get_post(&mut self, id: i64) -> Result<Post, BlogClientError> {
        let resp = self
            .client
            .get_post(GetPostRequest { id: id.to_string() })
            .await
            .map_err(Self::map_status)?
            .into_inner();

        resp.post
            .map(Self::map_post)
            .ok_or_else(|| BlogClientError::InvalidRequest("missing post in response".into()))
    }

    pub async fn update_post(
        &mut self,
        token: &str,
        id: i64,
        title: &str,
        content: &str,
    ) -> Result<Post, BlogClientError> {
        let req = Self::auth_request(
            UpdatePostRequest {
                id: id.to_string(),
                title: title.to_owned(),
                content: content.to_owned(),
            },
            token,
        )?;

        let resp = self
            .client
            .update_post(req)
            .await
            .map_err(Self::map_status)?
            .into_inner();

        resp.post
            .map(Self::map_post)
            .ok_or_else(|| BlogClientError::InvalidRequest("missing post in response".into()))
    }

    pub async fn delete_post(&mut self, token: &str, id: i64) -> Result<(), BlogClientError> {
        let req = Self::auth_request(DeletePostRequest { id: id.to_string() }, token)?;

        self.client
            .delete_post(req)
            .await
            .map_err(Self::map_status)?;

        Ok(())
    }

    pub async fn list_posts(
        &mut self,
        limit: i64,
        offset: i64,
    ) -> Result<ListPostsResponse, BlogClientError> {
        let resp = self
            .client
            .list_posts(ListPostsRequest {
                limit: limit.max(0) as u32,
                offset: offset.max(0) as u32,
            })
            .await
            .map_err(Self::map_status)?
            .into_inner();

        Ok(ListPostsResponse {
            posts: resp.posts.into_iter().map(Self::map_post).collect(),
            total: resp.total as i64,
            limit,
            offset,
        })
    }
}
