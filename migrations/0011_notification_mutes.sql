-- Bildirishnoma sozlamalari: foydalanuvchi o'chirgan toifalar (`social::NTF_CATS`). O'chirilgan toifa ro'yxatda,
-- hisoblagichda va nishonchada ko'rinmaydi; yozuvlar saqlanib qoladi — qayta yoqilsa yana chiqadi.
CREATE TABLE notification_mutes (
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    cat        TEXT NOT NULL CHECK (cat IN ('episodes', 'replies', 'fandub', 'other')),
    PRIMARY KEY (account_id, cat)
);
