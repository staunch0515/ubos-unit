# 经理清单（A2）—— SCN-601、603、604、605、606、608

姓名：____________　　用户名：____________　　浏览器：____________

- 地址：`https://<域名>/app/`。登录页填 **Username**、**Password**，点 **Sign in**。
- 界面是英文的，本清单里**加粗的英文**就是屏幕上的字。
- 待你审批的申请在 **Inbox** 的 **WAITING FOR YOUR APPROVAL (n)** 下面。每个条目的标题是 “Grant: Leave approval step …”，不写申请的代号；**认条目看 REQUEST 一栏**（申请在系统里的名称，如 `a1-3`，见总览第 4 节）和 **REQUESTER**。点 **REQUEST** 的链接可以打开申请看天数。
- 每个条目有 **Approve**、**Reject**、**Reassign**、**History** 四个按钮。**批准点 Approve**（点一次，页面上方显示 “Approved.”，条目消失）。**不要点 Reject 和 Reassign**：驳回要在申请页面上点 **Decline**（见 2.3 和总览第 7 节）。
- 日期表（P1、P2、Q1 … Q8）在 `00-overview-zh.md` 第 4 节，界面的用法在第 7 节。每天请在北京时间 08:00 之后操作。
- **重要：Q7（SCN-605 的申请）在 D4 之前不要点任何按钮。**

## 0. 升级之前（D1，在管理员的终端上）

- [ ] 0.1 员工提交 P1 之后，管理员输入批准命令，**你自己输入你的密码**。屏幕打印 `DONE: approve of a1-1 by <你的姓名>`。
- [ ] 0.2 P2 **不要批准**，留到升级之后。

## 1. SCN-608 升级时待审批的申请，升级后照常审批（D1，升级到 2.0 之后）

- [ ] 1.1 在浏览器登录，点 **Inbox**。**WAITING FOR YOUR APPROVAL** 下有员工的 P2：**REQUEST** 是 `a1-2`，**REQUESTER** 是员工，**DUE ON** 是升级前记下的到期日。
  （这条申请是 1.1 下提交的，升级后审批人仍然是你。条目上写 “Requested by admin”、**ASKED BY** admin，因为升级时由管理员办理了接管。）
  （管理员已经做过安全验证（管理员清单 4.2a）时，这里是 **(3)**：三个完全相同的 `a1-2` 条目，这是已知现象；没做过时是 **(1)**。实际看到：____ 条。）
- [ ] 1.2 在（第一个）条目上点 **Approve**。页面显示 “Approved.”，`a1-2` 的条目全部从收件箱消失（“Nothing waits for you.”）。
- [ ] 1.3 点 **Leave request**，打开 P1（`a1-1`）：状态 **Approved**，**Reason**（第二个）为 Vacation —— 升级前你批准的那条，原样可读。

## 2. SCN-601 批准和驳回短假（D1）

- [ ] 2.1 员工提交 Q1 后，**Inbox** 里出现 Q1（**REQUEST** `a1-3`，“Requested by <员工姓名>”）。点 **Approve**。
- [ ] 2.2 点 **Leave request** 打开 Q1：状态 **Approved**，**Days** 为 2；点 **History**，最上面一条有 “Approved by <你的姓名>” 和时间（UTC）。
- [ ] 2.3（A2）员工提交 Q2 后，**Inbox** 里出现 Q2（**REQUEST** `a1-4`）。**不要点条目上的 Reject。** 点 **REQUEST** 一栏的链接 `a1-4` 打开申请 → 点 **Decline** → 下一页写 “Nothing needs to be filled in.”，再点一次 **Decline** 按钮 → 页面显示 **Done.** 和 “RESULT: Rejected”。点 **Back to a1-4**：状态 **Rejected**。点 **Inbox**：Q2 的条目已经消失。

## 3. SCN-603 两级审批的第一级（D1）

- [ ] 3.1 员工提交 Q5（4 天）后，**Inbox** 里出现 Q5（**REQUEST** `a1-5`）。点 **Approve**。
- [ ] 3.2 打开 Q5：状态**仍是 Pending**，**Principal of the current approver** 变成部门负责人，**Level** 为 1。你的收件箱里不再有 Q5。

## 4. SCN-604 不能审批自己的申请（D1）

- [ ] 4.1 提交你自己的申请 Q6：导航 **Employee** → 点自己的名字 → **Request** → **Leave type** 键入 `annual`，**First day**、**Last day** 选 Q6 的日期（3 个工作日）→ 点表单下方的 **Request** 按钮 → **Done.** → **Open the result**（名称 `a2-1`）。
- [ ] 4.2 状态 **Pending**，**Principal of the current approver** 是**部门负责人**，不是你自己。
- [ ] 4.3 点 **Inbox**：Q6 在 **YOUR REQUESTS THAT WAIT FOR A DECISION (1)** 下面（**REQUEST** `a2-1`，**APPROVER** 是部门负责人），**没有 Approve 按钮**（只有 **Withdraw** 和 **History**，**都不要点**）；**WAITING FOR YOUR APPROVAL** 下没有 Q6。
- [ ] 4.4 打开 Q6（**Leave request** → `a2-1`）：**Decline** 是灰的，点不了（你只能 **Withdraw** 自己的申请，不能替自己做决定）。**这里也不要点 Withdraw。**
- [ ] 4.5 部门负责人批准后：Q6 状态 **Approved**；查自己的年假余额（**Employee** → 自己 → **Balance** → 键入 `annual` → 点 **Balance** 按钮）：BALANCE **12**。

## 5. SCN-605 超期不处理，申请自动升级（D1 – D4）

- [ ] 5.1 **D1**：员工提交 Q7 后，**Inbox** 的 **WAITING FOR YOUR APPROVAL** 下出现 Q7（**REQUEST** `a1-6`，**DUE ON** 是 D3 的日期）。**什么都不要点。**
- [ ] 5.2 **D3**（到期日）：Q7 仍在你的收件箱里。**仍然不要点。**
- [ ] 5.3 **D4，08:00 以后**：点 **Inbox**。Q7 已经**不在**待你审批的列表里 —— 它自动转给了部门负责人。

## 6. SCN-606 批准一条之后会被撤回的申请（D2）

- [ ] 6.1 员工提交 Q8（2 天）后，**Inbox** 里有**两个**条目：Q7（`a1-6`，通常排在上面）和 Q8（`a1-7`）。**只在 REQUEST 是 `a1-7` 的那个条目上点 Approve**；Q7 的条目不要碰。之后 Inbox 里只剩 Q7。
- [ ] 6.2 员工撤回后，点 **Leave request** 打开 Q8（`a1-7`）：状态 **Cancelled**。

## 偏差记录

| 步骤 | 时间 | 看到了什么 |
|---|---|---|
| | | |
| | | |

我确认以上打勾的步骤是我本人用自己的账号完成的，看到的结果与清单一致（偏差已写明）。

签名：____________　　日期：____________
