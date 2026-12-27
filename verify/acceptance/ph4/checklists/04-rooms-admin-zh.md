# 会议室管理员清单（R3）—— SCN-703 A3、704 A5、706、707

姓名：____________　　用户名：____________　　浏览器：____________

- 地址：`https://<域名>/app/`。你的角色是 `rooms.admin`：增加、停用会议室，审批**会议室负责人自己**的预订，必要时取消任何预订。
- 界面是英文的，**加粗的英文**就是屏幕上的字；界面用法见 `00-overview-zh.md` 第 7 节；**时间都是 UTC**。
- D1 上午管理员运行 `admin_rooms.py rooms` 时用的是你的账号（把你登记为会议室管理员，并建了三间会议室），请在场。

## 1. 核对设置；在浏览器里再加一间会议室（D1）

- [ ] 1.1 登录。导航里有 **Room**、**Booking**、**Rooms policy**、**Inbox**；**没有**请假系统的页面（SCN-707：只有 `rooms` 的角色）。
- [ ] 1.2 **Rooms policy** → 点那一条记录：**Rooms administrator** 是你的姓名。
- [ ] 1.3 **Room**：Atlas（4）、Birch（8）、Boardroom（16，**Requires approval**，**Room manager** 是 R2）。
- [ ] 1.4 在 **Rooms policy** 的记录上点 **Add room** → **Name** `Cedar`，**Capacity** `6`，其余不填 → 点 **Add room** 按钮。→ **Done.**；**Room** 列表里多了 Cedar。
- [ ] 1.5（权限）请 R1 看一眼自己的 **Rooms policy** 页面：**Add room** 对 R1 是灰的或点了被拒（`IAM.DENIED`）——普通用户不能加会议室。R1 看到的：__________

## 2. SCN-703 A3 审批负责人自己的预订（D1）

- [ ] 2.1 R2 提交 B6（Managers，Boardroom D3 `09:00`–`10:00`）后，点 **Inbox**：**WAITING FOR YOUR APPROVAL** 下有 Managers（申请人 R2）。点 **Approve** → “Approved.”。B6 状态 **Confirmed**。
- [ ] 2.2 R1、R4 提交的 Boardroom 预订（Offsite、Workshop）**不在**你的 Inbox 里——它们归会议室负责人 R2。

## 3. SCN-704 A5、SCN-706 A2 改期后的再次审批；一条预订的完整历史（D2）

- [ ] 3.1 R2 把 B6 改到 `10:00`–`11:00` 之后，Managers 再次出现在你的 **Inbox**。点 **Approve**。→ **Confirmed**。
- [ ] 3.2 打开 B6，点 **Cancel** → **Reason** 填 `Acceptance: history check` → 点 **Cancel** 按钮。→ **Cancelled**，**Cancelled by** 是你。
- [ ] 3.3 点 **History**：共五步，最新的在上——取消（你）、批准（你）、改期（R2，回到 Pending）、批准（你）、提交（R2）。每步有人名和时间（UTC）。实际看到的步数：____
- [ ] 3.4 D3 全部会议室的日历（选上 **Include ended bookings**）：Managers 的 Status 是 Cancelled。

## 4. 会议室停用（D2，可选；FR-ROOMS-012）

- [ ] 4.1 打开 Cedar，点 **Retire** → 确认。→ 状态变为已停用（Retired）。
- [ ] 4.2 请 R1 试着订 Cedar：**Book** 是灰的，或提交后红字以 `room_retired` 开头。R1 看到的：__________

## 偏差记录

| 步骤 | 时间 | 看到了什么 |
|---|---|---|
| | | |
| | | |

我确认以上打勾的步骤是我本人用自己的账号在浏览器里完成的，看到的结果与清单一致（偏差已写明）。

签名：____________　　日期：____________
