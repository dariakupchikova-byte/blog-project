use sqlx::PgPool;

use crate::domain::{error::DomainError, post::Post};

#[derive(Clone)]
pub struct PostgresPostRepository {
    pool: PgPool,
}

impl PostgresPostRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, post: &Post) -> Result<Post, DomainError> {
        sqlx::query_as::<_, Post>(
            "INSERT INTO posts (title, content, author_id, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5)
             RETURNING id, title, content, author_id, created_at, updated_at",
        )
        .bind(&post.title)
        .bind(&post.content)
        .bind(post.author_id)
        .bind(post.created_at)
        .bind(post.updated_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))
    }

    pub async fn find_by_id(&self, id: i64) -> Result<Option<Post>, DomainError> {
        sqlx::query_as::<_, Post>(
            "SELECT id, title, content, author_id, created_at, updated_at
             FROM posts
             WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))
    }

    pub async fn update(&self, id: i64, title: &str, content: &str) -> Result<Post, DomainError> {
        sqlx::query_as::<_, Post>(
            "UPDATE posts
             SET title = $1, content = $2, updated_at = NOW()
             WHERE id = $3
             RETURNING id, title, content, author_id, created_at, updated_at",
        )
        .bind(title)
        .bind(content)
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?
        .ok_or(DomainError::PostNotFound)
    }

    pub async fn delete(&self, id: i64) -> Result<(), DomainError> {
        let res = sqlx::query("DELETE FROM posts WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        if res.rows_affected() == 0 {
            return Err(DomainError::PostNotFound);
        }
        Ok(())
    }

    pub async fn list(&self, limit: i64, offset: i64) -> Result<(Vec<Post>, i64), DomainError> {
        let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM posts")
            .fetch_one(&self.pool)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let posts = sqlx::query_as::<_, Post>(
            "SELECT id, title, content, author_id, created_at, updated_at
             FROM posts
             ORDER BY created_at DESC
             LIMIT $1 OFFSET $2",
        )
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok((posts, total))
    }
}
