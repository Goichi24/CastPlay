# คู่มือตั้งค่า CastPlay Feedback Worker (Cloudflare Workers → GitHub Issues)

ระบบรับ Feedback ของ **CastPlay** ใช้ **Cloudflare Workers** (ฟรี 100,000 requests/วัน) เป็นตัวกลางสร้าง **GitHub Issues** ในรีโป `Goichi24/CastPlay` โดยอัตโนมัติ ผู้ใช้งานสามารถส่งบัคหรือข้อเสนอแนะได้ทันทีจากหน้า **About** โดยไม่ต้องล็อกอิน GitHub และไม่มีการฝัง Token ใดๆ ใน `CastPlay.exe`

---

## ขั้นตอนการตั้งค่า (3 ขั้นตอน)

### 1. สร้าง GitHub Fine-Grained Personal Access Token
1. เข้าไปที่ GitHub → **Settings** → **Developer settings** → **Personal access tokens** → **Fine-grained tokens** → กด **Generate new token**
2. ตั้งชื่อ Token (เช่น `castplay-feedback-worker`) และเลือก **Repository access** เป็น **Only select repositories** → เลือก **`Goichi24/CastPlay`**
3. ในหัวข้อ **Repository permissions** เปิดสิทธิ์เฉพาะ:
   - **Issues:** `Read and write`
   *(ไม่ต้องเปิดสิทธิ์อื่นเพิ่ม)*
4. กด **Generate token** แล้วคัดลอก Token เก็บไว้

### 2. Deploy โค้ดขึ้น Cloudflare Workers และใส่ Secret
1. เข้า [Cloudflare Dashboard](https://dash.cloudflare.com/) → **Workers & Pages** → กด **Create** → **Create Worker** (เช่นตั้งชื่อ `castplay-feedback`) แล้วกด **Deploy**
2. กด **Edit code** ลบโค้ดเดิมออก แล้วคัดลอกโค้ดทั้งหมดจากไฟล์ [`worker.js`](worker.js) มาวาง จากนั้นกด **Deploy**
3. กลับไปที่หน้าตั้งค่าของ Worker → **Settings** → **Variables and Secrets** → กด **Add**:
   - **Type:** `Secret`
   - **Variable name:** `GITHUB_TOKEN`
   - **Value:** วาง GitHub Fine-Grained Token จากขั้นตอนที่ 1
   - *(ไม่บังคับ)* เพิ่มตัวแปร `GITHUB_REPO` ค่า `Goichi24/CastPlay` หากต้องการเปลี่ยนรีโปปลายทาง
4. กด **Deploy** แล้วคัดลอก URL ของ Worker (เช่น `https://castplay-feedback.<your-subdomain>.workers.dev`)

### 3. เชื่อม URL กับ CastPlay แล้ว Build
เลือกได้ 2 วิธี:
- **วิธีที่ A (ใส่ในซอร์สโค้ด):** นำ URL ของ Worker ไปใส่ในค่าคงที่ `FEEDBACK_ENDPOINT_URL` ในไฟล์ `src/services/feedback.rs`
  ```rust
  pub const FEEDBACK_ENDPOINT_URL: &str = "https://castplay-feedback.<your-subdomain>.workers.dev";
  ```
- **วิธีที่ B (กำหนดตอน Build โดยไม่แก้โค้ด):** ตั้ง Environment Variable `CASTPLAY_FEEDBACK_URL` ก่อนสั่ง `cargo build --release`
  ```powershell
  $env:CASTPLAY_FEEDBACK_URL = "https://castplay-feedback.<your-subdomain>.workers.dev"
  cargo build --release
  ```

---

> **หมายเหตุความปลอดภัย:**
> - ตัว Worker มี IP Rate Limit อัตโนมัติ (สูงสุด 5 ครั้งต่อ IP ภายใน 10 นาที) และ sanitize Markdown/HTML/@mention เพื่อป้องกัน spam/abuse
> - ห้ามนำ `GITHUB_TOKEN` มาใส่ในซอร์สโค้ดหรือ commit ขึ้น Git เด็ดขาด
