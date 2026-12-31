import React, { useEffect, useState } from "react";
import {
  CheckCircle2,
  Eye,
  EyeOff,
  FolderOpen,
  KeyRound,
  Loader2,
  Lock,
  Route,
  Server,
  X,
  XCircle,
} from "lucide-react";
import type {
  AuthType,
  OsHint,
  ServerConfigInput,
  ServerConfigView,
  TestConnectionResult,
} from "../types";
import {
  getDefaultSshDir,
  pickPrivateKeyFile,
  testConnection,
} from "../api";

interface ServerModalProps {
  open: boolean;
  editing: ServerConfigView | null;
  existingGroups: string[];
  onClose: () => void;
  onSave: (input: ServerConfigInput) => Promise<void>;
}

export const ServerModal: React.FC<ServerModalProps> = ({
  open,
  editing,
  existingGroups,
  onClose,
  onSave,
}) => {
  const [name, setName] = useState("");
  const [group, setGroup] = useState("");
  const [host, setHost] = useState("");
  const [port, setPort] = useState("22");
  const [username, setUsername] = useState("root");
  const [osHint, setOsHint] = useState<OsHint>("auto");
  const [authType, setAuthType] = useState<AuthType>("private_key");
  const [password, setPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [privateKeyPath, setPrivateKeyPath] = useState("~/.ssh/id_ed25519");
  const [passphrase, setPassphrase] = useState("");
  const [enabled, setEnabled] = useState(true);

  // Jump host state
  const [useJump, setUseJump] = useState(false);
  const [jumpHost, setJumpHost] = useState("");
  const [jumpPort, setJumpPort] = useState("22");
  const [jumpUser, setJumpUser] = useState("root");
  const [jumpAuthType, setJumpAuthType] = useState<AuthType>("private_key");
  const [jumpPassword, setJumpPassword] = useState("");
  const [jumpKeyPath, setJumpKeyPath] = useState("~/.ssh/id_ed25519");
  const [jumpPassphrase, setJumpPassphrase] = useState("");

  const [testing, setTesting] = useState(false);
  const [testResult, setTestResult] = useState<TestConnectionResult | null>(null);
  const [saving, setSaving] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const [sshDir, setSshDir] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  useEffect(() => {
    if (!open) return;
    getDefaultSshDir().then(setSshDir).catch(() => {});
    setTestResult(null);
    setFormError(null);
    setShowPassword(false);

    if (editing) {
      setName(editing.name);
      setGroup(editing.group);
      setHost(editing.host);
      setPort(String(editing.port));
      setUsername(editing.username);
      setOsHint(editing.os_hint);
      setAuthType(editing.auth_type);
      setPassword("");
      setPrivateKeyPath(editing.private_key_path ?? "");
      setPassphrase("");
      setEnabled(editing.enabled);

      if (editing.jump_host) {
        setUseJump(true);
        setJumpHost(editing.jump_host.host);
        setJumpPort(String(editing.jump_host.port));
        setJumpUser(editing.jump_host.username);
        setJumpAuthType(editing.jump_host.auth_type);
        setJumpPassword("");
        setJumpKeyPath(editing.jump_host.private_key_path ?? "");
        setJumpPassphrase("");
      } else {
        setUseJump(false);
        setJumpHost("");
        setJumpPort("22");
        setJumpUser("root");
        setJumpAuthType("private_key");
        setJumpPassword("");
        setJumpKeyPath("~/.ssh/id_ed25519");
        setJumpPassphrase("");
      }
    } else {
      setName("");
      setGroup("");
      setHost("");
      setPort("22");
      setUsername("root");
      setOsHint("auto");
      setAuthType("private_key");
      setPassword("");
      setPrivateKeyPath("~/.ssh/id_ed25519");
      setPassphrase("");
      setEnabled(true);
      setUseJump(false);
      setJumpHost("");
      setJumpPort("22");
      setJumpUser("root");
      setJumpAuthType("private_key");
      setJumpPassword("");
      setJumpKeyPath("~/.ssh/id_ed25519");
      setJumpPassphrase("");
    }
  }, [open, editing]);

  if (!open) return null;

  const buildInput = (): ServerConfigInput => ({
    id: editing?.id ?? null,
    name: name.trim() || host.trim(),
    group: group.trim(),
    host: host.trim(),
    port: Math.max(1, Math.min(65535, parseInt(port, 10) || 22)),
    username: username.trim(),
    auth_type: authType,
    password: password || null,
    private_key_path: privateKeyPath.trim() || null,
    passphrase: passphrase || null,
    keep_existing_secrets: Boolean(editing),
    os_hint: osHint,
    enabled,
    jump_host:
      useJump && jumpHost.trim()
        ? {
            host: jumpHost.trim(),
            port: Math.max(1, Math.min(65535, parseInt(jumpPort, 10) || 22)),
            username: jumpUser.trim() || "root",
            auth_type: jumpAuthType,
            password: jumpPassword || null,
            private_key_path: jumpKeyPath.trim() || null,
            passphrase: jumpPassphrase || null,
            keep_existing_secrets: Boolean(editing?.jump_host),
          }
        : null,
  });

  const handleTest = async () => {
    setFormError(null);
    setTestResult(null);
    if (!host.trim() || !username.trim()) {
      setFormError("请先填写服务器地址和用户名");
      return;
    }
    setTesting(true);
    try {
      const res = await testConnection(buildInput());
      setTestResult(res);
    } catch (e) {
      setFormError(String(e));
    } finally {
      setTesting(false);
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setFormError(null);
    if (!host.trim()) {
      setFormError("服务器地址不能为空");
      return;
    }
    if (!username.trim()) {
      setFormError("SSH 用户名不能为空");
      return;
    }
    setSaving(true);
    try {
      await onSave(buildInput());
      onClose();
    } catch (err) {
      setFormError(String(err));
    } finally {
      setSaving(false);
    }
  };

  const browseKey = async (target: "main" | "jump") => {
    const picked = await pickPrivateKeyFile(sshDir);
    if (picked) {
      if (target === "main") setPrivateKeyPath(picked);
      else setJumpKeyPath(picked);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <div className="modal-title">
            <Server size={18} />
            <span>{editing ? "编辑服务器配置" : "添加远程服务器"}</span>
          </div>
          <button className="icon-btn" onClick={onClose} title="关闭">
            <X size={18} />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="modal-body">
          <div className="form-grid-2">
            <label className="field">
              <span>显示名称（备注）</span>
              <input
                type="text"
                placeholder="例如：GPU-Node-01"
                value={name}
                onChange={(e) => setName(e.target.value)}
              />
            </label>
            <label className="field">
              <span>分组标签（可选）</span>
              <input
                type="text"
                list="server-group-datalist"
                placeholder="例如：生产环境 / 实验室 / Windows"
                value={group}
                onChange={(e) => setGroup(e.target.value)}
              />
              <datalist id="server-group-datalist">
                {existingGroups.map((g) => (
                  <option key={g} value={g} />
                ))}
              </datalist>
            </label>
          </div>

          <div className="form-grid-host">
            <label className="field">
              <span>主机地址 / IP *</span>
              <input
                type="text"
                required
                placeholder="192.168.1.100 或 server.example.com"
                value={host}
                onChange={(e) => setHost(e.target.value)}
              />
            </label>
            <label className="field">
              <span>SSH 端口</span>
              <input
                type="number"
                min={1}
                max={65535}
                value={port}
                onChange={(e) => setPort(e.target.value)}
              />
            </label>
            <label className="field">
              <span>用户名 *</span>
              <input
                type="text"
                required
                placeholder="root / ubuntu / Administrator"
                value={username}
                onChange={(e) => setUsername(e.target.value)}
              />
            </label>
          </div>

          <div className="form-grid-2">
            <div className="field">
              <span>认证方式</span>
              <div className="seg-control">
                <button
                  type="button"
                  className={authType === "private_key" ? "active" : ""}
                  onClick={() => setAuthType("private_key")}
                >
                  <KeyRound size={13} /> SSH 私钥
                </button>
                <button
                  type="button"
                  className={authType === "password" ? "active" : ""}
                  onClick={() => setAuthType("password")}
                >
                  <Lock size={13} /> 密码登录
                </button>
              </div>
            </div>
            <div className="field">
              <span>目标操作系统</span>
              <div className="seg-control">
                <button
                  type="button"
                  className={osHint === "auto" ? "active" : ""}
                  onClick={() => setOsHint("auto")}
                >
                  自动识别
                </button>
                <button
                  type="button"
                  className={osHint === "linux" ? "active" : ""}
                  onClick={() => setOsHint("linux")}
                >
                  Linux
                </button>
                <button
                  type="button"
                  className={osHint === "windows" ? "active" : ""}
                  onClick={() => setOsHint("windows")}
                >
                  Windows
                </button>
              </div>
            </div>
          </div>

          {authType === "private_key" ? (
            <div className="form-grid-2">
              <label className="field">
                <span>私钥文件路径</span>
                <div className="input-with-btn">
                  <input
                    type="text"
                    placeholder="~/.ssh/id_ed25519（留空自动查找）"
                    value={privateKeyPath}
                    onChange={(e) => setPrivateKeyPath(e.target.value)}
                  />
                  <button
                    type="button"
                    className="btn-secondary btn-sm"
                    onClick={() => browseKey("main")}
                    title="浏览私钥文件"
                  >
                    <FolderOpen size={14} />
                  </button>
                </div>
              </label>
              <label className="field">
                <span>私钥口令（如私钥未加密可留空）</span>
                <input
                  type="password"
                  placeholder={
                    editing?.has_passphrase
                      ? "已通过 DPAPI 加密保存，留空保持不变"
                      : "可选"
                  }
                  value={passphrase}
                  onChange={(e) => setPassphrase(e.target.value)}
                />
              </label>
            </div>
          ) : (
            <label className="field">
              <span>SSH 登录密码（本机 Windows DPAPI 加密保存）</span>
              <div className="input-with-btn">
                <input
                  type={showPassword ? "text" : "password"}
                  placeholder={
                    editing?.has_password
                      ? "已通过 DPAPI 加密保存，留空保持不变"
                      : "输入 SSH 密码"
                  }
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                />
                <button
                  type="button"
                  className="btn-secondary btn-sm"
                  onClick={() => setShowPassword((v) => !v)}
                  title={showPassword ? "隐藏密码" : "显示密码"}
                >
                  {showPassword ? <EyeOff size={14} /> : <Eye size={14} />}
                </button>
              </div>
            </label>
          )}

          {/* Optional ProxyJump / Bastion */}
          <div className="jump-section">
            <label className="checkbox-row">
              <input
                type="checkbox"
                checked={useJump}
                onChange={(e) => setUseJump(e.target.checked)}
              />
              <Route size={14} />
              <span>通过跳板机 (ProxyJump / Bastion) 连接</span>
            </label>

            {useJump && (
              <div className="jump-fields">
                <div className="form-grid-host">
                  <label className="field">
                    <span>跳板机地址</span>
                    <input
                      type="text"
                      placeholder="bastion.example.com"
                      value={jumpHost}
                      onChange={(e) => setJumpHost(e.target.value)}
                    />
                  </label>
                  <label className="field">
                    <span>端口</span>
                    <input
                      type="number"
                      min={1}
                      max={65535}
                      value={jumpPort}
                      onChange={(e) => setJumpPort(e.target.value)}
                    />
                  </label>
                  <label className="field">
                    <span>跳板机用户</span>
                    <input
                      type="text"
                      value={jumpUser}
                      onChange={(e) => setJumpUser(e.target.value)}
                    />
                  </label>
                </div>
                <div className="form-grid-2">
                  <div className="field">
                    <span>跳板机认证</span>
                    <div className="seg-control">
                      <button
                        type="button"
                        className={
                          jumpAuthType === "private_key" ? "active" : ""
                        }
                        onClick={() => setJumpAuthType("private_key")}
                      >
                        私钥
                      </button>
                      <button
                        type="button"
                        className={jumpAuthType === "password" ? "active" : ""}
                        onClick={() => setJumpAuthType("password")}
                      >
                        密码
                      </button>
                    </div>
                  </div>
                  {jumpAuthType === "private_key" ? (
                    <label className="field">
                      <span>跳板机私钥</span>
                      <div className="input-with-btn">
                        <input
                          type="text"
                          value={jumpKeyPath}
                          onChange={(e) => setJumpKeyPath(e.target.value)}
                        />
                        <button
                          type="button"
                          className="btn-secondary btn-sm"
                          onClick={() => browseKey("jump")}
                        >
                          <FolderOpen size={14} />
                        </button>
                      </div>
                    </label>
                  ) : (
                    <label className="field">
                      <span>跳板机密码</span>
                      <input
                        type="password"
                        placeholder={
                          editing?.jump_host?.has_password
                            ? "留空保持原密码"
                            : "输入密码"
                        }
                        value={jumpPassword}
                        onChange={(e) => setJumpPassword(e.target.value)}
                      />
                    </label>
                  )}
                </div>
              </div>
            )}
          </div>

          {formError && (
            <div className="test-banner banner-err">
              <XCircle size={15} />
              <span>{formError}</span>
            </div>
          )}

          {testResult && (
            <div
              className={`test-banner ${
                testResult.success ? "banner-ok" : "banner-err"
              }`}
            >
              {testResult.success ? (
                <CheckCircle2 size={16} />
              ) : (
                <XCircle size={16} />
              )}
              <div className="test-banner-text">
                <div>
                  <strong>
                    {testResult.success
                      ? `连接成功 (${testResult.latency_ms}ms)`
                      : "连接测试失败"}
                  </strong>
                  {!testResult.success && ` — ${testResult.message}`}
                </div>
                {testResult.success && (
                  <div className="test-meta-line">
                    {testResult.hostname} · {testResult.os_name} ·{" "}
                    {testResult.cpu_cores} 核 · {testResult.gpu_summary}
                  </div>
                )}
              </div>
            </div>
          )}

          <div className="modal-footer">
            <button
              type="button"
              className="btn-secondary"
              disabled={testing || saving}
              onClick={handleTest}
            >
              {testing ? (
                <>
                  <Loader2 size={14} className="spin" /> 测试中...
                </>
              ) : (
                "测试 SSH 连接"
              )}
            </button>
            <div className="modal-footer-right">
              <button
                type="button"
                className="btn-ghost"
                onClick={onClose}
                disabled={saving}
              >
                取消
              </button>
              <button
                type="submit"
                className="btn-primary"
                disabled={saving || testing}
              >
                {saving ? "保存中..." : editing ? "保存修改" : "添加并开始监控"}
              </button>
            </div>
          </div>
        </form>
      </div>
    </div>
  );
};
