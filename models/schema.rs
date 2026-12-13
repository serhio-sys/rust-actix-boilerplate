diesel::table! {
    users (id) {
        id -> Uuid,
        first_name -> Text,
        last_name -> Text,
        email -> Text,
        phone -> Nullable<Text>,
        password -> Text,
        role -> Text,
        auth_provider -> Nullable<Text>,
        created_date -> Timestamp,
        updated_date -> Timestamp,
        deleted_date -> Nullable<Timestamp>,
    }
}

diesel::table! {
    sessions (user_id, uuid) {
        user_id -> Uuid,
        uuid -> Uuid,
    }
}
