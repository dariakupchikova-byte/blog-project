mod application;
mod data;
mod domain;
mod infrastructure;
mod presentation;

pub mod blog {
    tonic::include_proto!("blog");
}

use actix_cors::Cors;
use actix_web::{middleware::Logger, web, App, HttpServer};
use actix_web_httpauth::middleware::HttpAuthentication;
use std::sync::Arc;
use tonic::transport::Server;

use crate::{
    application::{auth_service::AuthService, blog_service::BlogService},
    blog::blog_service_server::BlogServiceServer,
    data::{post_repository::PostgresPostRepository, user_repository::PostgresUserRepository},
    infrastructure::{database, jwt::JwtService, logging},
    presentation::{grpc_service::BlogGrpcService, http_handlers, middleware::jwt_validator},
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    dotenvy::from_filename("blog-server/.env").ok();

    logging::init_logging();

    let database_url = std::env::var("DATABASE_URL")?;
    let jwt_secret = std::env::var("JWT_SECRET")?;
    let http_addr = std::env::var("HTTP_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into());
    let grpc_addr = std::env::var("GRPC_ADDR").unwrap_or_else(|_| "0.0.0.0:50051".into());

    let pool = database::create_pool(&database_url).await?;
    database::run_migrations(&pool).await?;

    let jwt_service = JwtService::new(&jwt_secret);
    let user_repo = PostgresUserRepository::new(pool.clone());
    let post_repo = PostgresPostRepository::new(pool);

    let auth_service = Arc::new(AuthService::new(user_repo, jwt_service.clone()));
    let blog_service = Arc::new(BlogService::new(post_repo));

    let http_auth_service = auth_service.clone();
    let http_blog_service = blog_service.clone();
    let http_jwt = jwt_service.clone();

    let http_server = HttpServer::new(move || {
        let cors = Cors::default()
            .allow_any_origin()
            .allowed_methods(vec!["GET", "POST", "PUT", "DELETE", "OPTIONS"])
            .allow_any_header()
            .max_age(3600);

        let auth_middleware = HttpAuthentication::bearer(jwt_validator);

        App::new()
            .wrap(Logger::default())
            .wrap(cors)
            .app_data(web::Data::new(http_auth_service.clone()))
            .app_data(web::Data::new(http_blog_service.clone()))
            .app_data(web::Data::new(http_jwt.clone()))
            .service(
                web::scope("/api")
                    .service(
                        web::scope("/auth")
                            .route("/register", web::post().to(http_handlers::register))
                            .route("/login", web::post().to(http_handlers::login)),
                    )
                    .route("/posts", web::get().to(http_handlers::list_posts))
                    .route("/posts/{id}", web::get().to(http_handlers::get_post))
                    .service(
                        web::scope("/posts")
                            .wrap(auth_middleware)
                            .route("", web::post().to(http_handlers::create_post))
                            .route("/{id}", web::put().to(http_handlers::update_post))
                            .route("/{id}", web::delete().to(http_handlers::delete_post)),
                    ),
            )
    })
    .bind(&http_addr)?
    .run();

    let grpc_service = BlogGrpcService::new(auth_service, blog_service, jwt_service);
    let grpc_socket = grpc_addr.parse()?;

    let grpc_server = Server::builder()
        .add_service(BlogServiceServer::new(grpc_service))
        .serve(grpc_socket);

    tracing::info!("HTTP server listening on {}", http_addr);
    tracing::info!("gRPC server listening on {}", grpc_addr);

    tokio::select! {
        res = http_server => {
            res?;
        }
        res = grpc_server => {
            res?;
        }
    }

    Ok(())
}
