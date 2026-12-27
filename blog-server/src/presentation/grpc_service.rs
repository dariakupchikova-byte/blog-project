use std::sync::Arc;
use tonic::{metadata::MetadataMap, Request, Response, Status};

use crate::{
    application::{auth_service::AuthService, blog_service::BlogService},
    blog::{
        blog_service_server::BlogService as BlogServiceTrait, AuthResponse, CreatePostRequest,
        DeletePostRequest, DeletePostResponse, GetPostRequest, ListPostsRequest,
        ListPostsResponse, LoginRequest, Post as ProtoPost, PostResponse, RegisterRequest,
        UpdatePostRequest, User as ProtoUser,
    },
    domain::{
        error::DomainError,
        post::{CreatePostRequest as DomainCreatePost, Post as DomainPost, UpdatePostRequest as DomainUpdatePost},
        user::{LoginUserRequest, RegisterUserRequest, User as DomainUser},
    },
    infrastructure::jwt::JwtService,
};

pub struct BlogGrpcService {
    auth_service: Arc<AuthService>,
    blog_service: Arc<BlogService>,
    jwt_service: JwtService,
}

impl BlogGrpcService {
    pub fn new(
        auth_service: Arc<AuthService>,
        blog_service: Arc<BlogService>,
        jwt_service: JwtService,
    ) -> Self {
        Self {
            auth_service,
            blog_service,
            jwt_service,
        }
    }

    fn extract_user_id(&self, metadata: &MetadataMap) -> Result<i64, Status> {
        let raw = metadata
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| Status::unauthenticated("missing authorization metadata"))?;

        let token = raw
            .strip_prefix("Bearer ")
            .ok_or_else(|| Status::unauthenticated("invalid authorization format"))?;

        let claims = self
            .jwt_service
            .verify_token(token)
            .map_err(|_| Status::unauthenticated("invalid or expired token"))?;

        Ok(claims.user_id)
    }
}

fn map_domain_err(err: DomainError) -> Status {
    match err {
        DomainError::UserNotFound | DomainError::PostNotFound => Status::not_found(err.to_string()),
        DomainError::UserAlreadyExists => Status::already_exists(err.to_string()),
        DomainError::InvalidCredentials => Status::unauthenticated(err.to_string()),
        DomainError::Forbidden => Status::permission_denied(err.to_string()),
        DomainError::Validation(_) => Status::invalid_argument(err.to_string()),
        DomainError::Internal(_) => Status::internal(err.to_string()),
    }
}

fn to_proto_user(u: DomainUser) -> ProtoUser {
    ProtoUser {
        id: u.id.to_string(),
        username: u.username,
        email: u.email,
        created_at: u.created_at.to_rfc3339(),
    }
}

fn to_proto_post(p: DomainPost) -> ProtoPost {
    ProtoPost {
        id: p.id.to_string(),
        title: p.title,
        content: p.content,
        author_id: p.author_id.to_string(),
        created_at: p.created_at.to_rfc3339(),
        updated_at: p.updated_at.to_rfc3339(),
    }
}

#[tonic::async_trait]
impl BlogServiceTrait for BlogGrpcService {
    async fn register(&self, request: Request<RegisterRequest>) -> Result<Response<AuthResponse>, Status> {
        let req = request.into_inner();
        let (token, user) = self
            .auth_service
            .register(RegisterUserRequest {
                username: req.username,
                email: req.email,
                password: req.password,
            })
            .await
            .map_err(map_domain_err)?;

        Ok(Response::new(AuthResponse {
            access_token: token,
            user: Some(to_proto_user(user)),
        }))
    }

    async fn login(&self, request: Request<LoginRequest>) -> Result<Response<AuthResponse>, Status> {
        let req = request.into_inner();
        let (token, user) = self
            .auth_service
            .login(LoginUserRequest {
                username: req.username,
                password: req.password,
            })
            .await
            .map_err(map_domain_err)?;

        Ok(Response::new(AuthResponse {
            access_token: token,
            user: Some(to_proto_user(user)),
        }))
    }

    async fn create_post(&self, request: Request<CreatePostRequest>) -> Result<Response<PostResponse>, Status> {
        let user_id = self.extract_user_id(request.metadata())?;
        let req = request.into_inner();

        let post = self
            .blog_service
            .create_post(
                user_id,
                DomainCreatePost {
                    title: req.title,
                    content: req.content,
                },
            )
            .await
            .map_err(map_domain_err)?;

        Ok(Response::new(PostResponse {
            post: Some(to_proto_post(post)),
        }))
    }

    async fn get_post(&self, request: Request<GetPostRequest>) -> Result<Response<PostResponse>, Status> {
        let id: i64 = request
            .into_inner()
            .id
            .parse()
            .map_err(|_| Status::invalid_argument("invalid post id"))?;

        let post = self.blog_service.get_post(id).await.map_err(map_domain_err)?;

        Ok(Response::new(PostResponse {
            post: Some(to_proto_post(post)),
        }))
    }

    async fn update_post(&self, request: Request<UpdatePostRequest>) -> Result<Response<PostResponse>, Status> {
        let user_id = self.extract_user_id(request.metadata())?;
        let req = request.into_inner();
        let id: i64 = req
            .id
            .parse()
            .map_err(|_| Status::invalid_argument("invalid post id"))?;

        let post = self
            .blog_service
            .update_post(
                id,
                user_id,
                DomainUpdatePost {
                    title: req.title,
                    content: req.content,
                },
            )
            .await
            .map_err(map_domain_err)?;

        Ok(Response::new(PostResponse {
            post: Some(to_proto_post(post)),
        }))
    }

    async fn delete_post(
        &self,
        request: Request<DeletePostRequest>,
    ) -> Result<Response<DeletePostResponse>, Status> {
        let user_id = self.extract_user_id(request.metadata())?;
        let id: i64 = request
            .into_inner()
            .id
            .parse()
            .map_err(|_| Status::invalid_argument("invalid post id"))?;

        self.blog_service
            .delete_post(id, user_id)
            .await
            .map_err(map_domain_err)?;

        Ok(Response::new(DeletePostResponse { success: true }))
    }

    async fn list_posts(&self, request: Request<ListPostsRequest>) -> Result<Response<ListPostsResponse>, Status> {
        let req = request.into_inner();
        let limit = if req.limit == 0 { 10 } else { req.limit as i64 };
        let offset = req.offset as i64;

        let (posts, total) = self
            .blog_service
            .list_posts(limit, offset)
            .await
            .map_err(map_domain_err)?;

        Ok(Response::new(ListPostsResponse {
            posts: posts.into_iter().map(to_proto_post).collect(),
            total: total as u64,
        }))
    }
}
