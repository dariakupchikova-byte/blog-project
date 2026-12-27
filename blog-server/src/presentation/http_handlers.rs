use actix_web::{web, HttpResponse};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::{
    application::{auth_service::AuthService, blog_service::BlogService},
    domain::{
        error::DomainError,
        post::{CreatePostRequest, Post, UpdatePostRequest},
        user::{LoginUserRequest, RegisterUserRequest, User},
    },
    presentation::middleware::AuthenticatedUser,
};

#[derive(Serialize)]
struct AuthResponseBody {
    token: String,
    user: User,
}

#[derive(Deserialize)]
pub struct ListPostsQuery {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Serialize)]
struct ListPostsResponseBody {
    posts: Vec<Post>,
    total: i64,
    limit: i64,
    offset: i64,
}

pub async fn register(
    auth_service: web::Data<Arc<AuthService>>,
    body: web::Json<RegisterUserRequest>,
) -> Result<HttpResponse, DomainError> {
    let (token, user) = auth_service.register(body.into_inner()).await?;
    Ok(HttpResponse::Created().json(AuthResponseBody { token, user }))
}

pub async fn login(
    auth_service: web::Data<Arc<AuthService>>,
    body: web::Json<LoginUserRequest>,
) -> Result<HttpResponse, DomainError> {
    let (token, user) = auth_service.login(body.into_inner()).await?;
    Ok(HttpResponse::Ok().json(AuthResponseBody { token, user }))
}

pub async fn create_post(
    user: AuthenticatedUser,
    blog_service: web::Data<Arc<BlogService>>,
    body: web::Json<CreatePostRequest>,
) -> Result<HttpResponse, DomainError> {
    let post = blog_service
        .create_post(user.user_id, body.into_inner())
        .await?;
    Ok(HttpResponse::Created().json(post))
}

pub async fn get_post(
    path: web::Path<i64>,
    blog_service: web::Data<Arc<BlogService>>,
) -> Result<HttpResponse, DomainError> {
    let post = blog_service.get_post(path.into_inner()).await?;
    Ok(HttpResponse::Ok().json(post))
}

pub async fn update_post(
    user: AuthenticatedUser,
    path: web::Path<i64>,
    blog_service: web::Data<Arc<BlogService>>,
    body: web::Json<UpdatePostRequest>,
) -> Result<HttpResponse, DomainError> {
    let post = blog_service
        .update_post(path.into_inner(), user.user_id, body.into_inner())
        .await?;
    Ok(HttpResponse::Ok().json(post))
}

pub async fn delete_post(
    user: AuthenticatedUser,
    path: web::Path<i64>,
    blog_service: web::Data<Arc<BlogService>>,
) -> Result<HttpResponse, DomainError> {
    blog_service
        .delete_post(path.into_inner(), user.user_id)
        .await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn list_posts(
    query: web::Query<ListPostsQuery>,
    blog_service: web::Data<Arc<BlogService>>,
) -> Result<HttpResponse, DomainError> {
    let limit = query.limit.unwrap_or(10);
    let offset = query.offset.unwrap_or(0);
    let (posts, total) = blog_service.list_posts(limit, offset).await?;

    Ok(HttpResponse::Ok().json(ListPostsResponseBody {
        posts,
        total,
        limit,
        offset,
    }))
}
