use crate::{
    data::post_repository::PostgresPostRepository,
    domain::{
        error::DomainError,
        post::{CreatePostRequest, Post, UpdatePostRequest},
    },
};

pub struct BlogService {
    post_repo: PostgresPostRepository,
}

impl BlogService {
    pub fn new(post_repo: PostgresPostRepository) -> Self {
        Self { post_repo }
    }

    pub async fn create_post(&self, author_id: i64, req: CreatePostRequest) -> Result<Post, DomainError> {
        if req.title.trim().is_empty() || req.content.trim().is_empty() {
            return Err(DomainError::Validation("title and content must not be empty".into()));
        }

        let post = Post::new(req.title.trim().to_owned(), req.content, author_id);
        self.post_repo.create(&post).await
    }

    pub async fn get_post(&self, id: i64) -> Result<Post, DomainError> {
        self.post_repo
            .find_by_id(id)
            .await?
            .ok_or(DomainError::PostNotFound)
    }

    pub async fn update_post(
        &self,
        id: i64,
        user_id: i64,
        req: UpdatePostRequest,
    ) -> Result<Post, DomainError> {
        if req.title.trim().is_empty() || req.content.trim().is_empty() {
            return Err(DomainError::Validation("title and content must not be empty".into()));
        }

        let existing = self.get_post(id).await?;
        if existing.author_id != user_id {
            return Err(DomainError::Forbidden);
        }

        self.post_repo.update(id, req.title.trim(), &req.content).await
    }

    pub async fn delete_post(&self, id: i64, user_id: i64) -> Result<(), DomainError> {
        let existing = self.get_post(id).await?;
        if existing.author_id != user_id {
            return Err(DomainError::Forbidden);
        }

        self.post_repo.delete(id).await
    }

    pub async fn list_posts(&self, limit: i64, offset: i64) -> Result<(Vec<Post>, i64), DomainError> {
        let safe_limit = limit.clamp(1, 100);
        let safe_offset = offset.max(0);
        self.post_repo.list(safe_limit, safe_offset).await
    }
}
