//! Row values and the Arrow builders that buffer them.

use std::sync::Arc;

use arrow_array::builder::{
    BooleanBuilder, Float32Builder, Float64Builder, Int64Builder, ListBuilder, StringBuilder,
    UInt32Builder,
};
use arrow_array::ArrayRef;
use hotwash_format::{Column, Ty};

/// One cell of a row.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Null, only in a nullable column.
    Null,
    /// [`Ty::I64`].
    I64(i64),
    /// [`Ty::U32`].
    U32(u32),
    /// [`Ty::F32`].
    F32(f32),
    /// [`Ty::F64`].
    F64(f64),
    /// [`Ty::Bool`].
    Bool(bool),
    /// [`Ty::Str`].
    Str(String),
    /// [`Ty::ListF32`].
    ListF32(Vec<f32>),
    /// [`Ty::ListU32`].
    ListU32(Vec<u32>),
    /// [`Ty::Json`]: JSON text.
    Json(String),
}

/// A row: the values in the table's column order, `t` first.
pub type Row = Vec<Value>;

impl Value {
    /// Whether this value fits the column.
    pub(crate) fn fits(&self, col: &Column) -> bool {
        matches!(
            (self, col.ty),
            (Self::I64(_), Ty::I64)
                | (Self::U32(_), Ty::U32)
                | (Self::F32(_), Ty::F32)
                | (Self::F64(_), Ty::F64)
                | (Self::Bool(_), Ty::Bool)
                | (Self::Str(_), Ty::Str)
                | (Self::ListF32(_), Ty::ListF32)
                | (Self::ListU32(_), Ty::ListU32)
                | (Self::Json(_), Ty::Json)
        ) || (matches!(self, Self::Null) && col.nullable)
    }
}

/// A builder for one column.
pub(crate) enum ColBuilder {
    I64(Int64Builder),
    U32(UInt32Builder),
    F32(Float32Builder),
    F64(Float64Builder),
    Bool(BooleanBuilder),
    Str(StringBuilder),
    ListF32(ListBuilder<Float32Builder>),
    ListU32(ListBuilder<UInt32Builder>),
}

impl ColBuilder {
    pub(crate) fn new(ty: Ty) -> Self {
        match ty {
            Ty::I64 => Self::I64(Int64Builder::new()),
            Ty::U32 => Self::U32(UInt32Builder::new()),
            Ty::F32 => Self::F32(Float32Builder::new()),
            Ty::F64 => Self::F64(Float64Builder::new()),
            Ty::Bool => Self::Bool(BooleanBuilder::new()),
            Ty::Str | Ty::Json => Self::Str(StringBuilder::new()),
            Ty::ListF32 => Self::ListF32(ListBuilder::new(Float32Builder::new())),
            Ty::ListU32 => Self::ListU32(ListBuilder::new(UInt32Builder::new())),
        }
    }

    /// Appends a value already checked with [`Value::fits`].
    pub(crate) fn append(&mut self, v: Value) {
        match (self, v) {
            (Self::I64(b), Value::I64(x)) => b.append_value(x),
            (Self::U32(b), Value::U32(x)) => b.append_value(x),
            (Self::F32(b), Value::F32(x)) => b.append_value(x),
            (Self::F64(b), Value::F64(x)) => b.append_value(x),
            (Self::Bool(b), Value::Bool(x)) => b.append_value(x),
            (Self::Str(b), Value::Str(x) | Value::Json(x)) => b.append_value(x),
            (Self::ListF32(b), Value::ListF32(x)) => {
                b.values().append_slice(&x);
                b.append(true);
            }
            (Self::ListU32(b), Value::ListU32(x)) => {
                b.values().append_slice(&x);
                b.append(true);
            }
            (Self::I64(b), _) => b.append_null(),
            (Self::U32(b), _) => b.append_null(),
            (Self::F32(b), _) => b.append_null(),
            (Self::F64(b), _) => b.append_null(),
            (Self::Bool(b), _) => b.append_null(),
            (Self::Str(b), _) => b.append_null(),
            (Self::ListF32(b), _) => b.append_null(),
            (Self::ListU32(b), _) => b.append_null(),
        }
    }

    pub(crate) fn finish(&mut self) -> ArrayRef {
        match self {
            Self::I64(b) => Arc::new(b.finish()),
            Self::U32(b) => Arc::new(b.finish()),
            Self::F32(b) => Arc::new(b.finish()),
            Self::F64(b) => Arc::new(b.finish()),
            Self::Bool(b) => Arc::new(b.finish()),
            Self::Str(b) => Arc::new(b.finish()),
            Self::ListF32(b) => Arc::new(b.finish()),
            Self::ListU32(b) => Arc::new(b.finish()),
        }
    }
}
