import React, { useEffect, useState } from "react";
import { CheckSquare, Download, FileCode, Route, Square, X } from "lucide-react";
import { listSshConfigEntries } from "../api";
import type { ServerConfigInput, SshConfigEntry } from "../types";

interface SshImportModalProps {
  open: boolean;
  existingHosts: Set<string>;
  onClose: () => void;
  onImport: (inputs: ServerConfigInput[]) => Promise<void>;
}

export const SshImportModal: React.FC<SshImportModalProps> = ({
  open,
  existingHosts,
  onClose,
  onImport,
}) => {
  const [entries, setEntries] = useState<SshConfigEntry[]>([]);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [group, setGroup] = useState("SSH导入");
  const [loading, setLoading] = useState(false);
  const [importing, setImporting] = useState(false);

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
    setLoading(true);
    listSshConfigEntries()
      .then((list) => {
        setEntries(list);
        const init = new Set<string>();
        for (const item of list) {
          const key = `${item.username}@${item.host}:${item.port}`;
          if (!existingHosts.has(key)) {
            init.add(item.alias);
          }
        }
        setSelected(init);
      })
      .catch(() => setEntries([]))
      .finally(() => setLoading(false));
  }, [open, existingHosts]);

  if (!open) return null;

  const toggle = (alias: string) => {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(alias)) next.delete(alias);
      else next.add(alias);
      return next;
    });
  };

  const handleImport = async () => {
    const picked = entries.filter((e) => selected.has(e.alias));
    if (picked.length === 0) return;
    setImporting(true);
    try {
      const entryByAlias = new Map(entries.map((e) => [e.alias, e]));
      const inputs: ServerConfigInput[] = picked.map((e) => {
        let jumpHost = null;
        if (e.proxy_jump) {
          const ref = entryByAlias.get(e.proxy_jump);
          if (ref) {
            jumpHost = {
              host: ref.host,
              port: ref.port,
              username: ref.username,
              auth_type: "private_key" as const,
              password: null,
              private_key_path: ref.identity_file,
              passphrase: null,
              keep_existing_secrets: false,
            };
          } else {
            const [uPart, hPart] = e.proxy_jump.includes("@")
              ? e.proxy_jump.split("@", 2)
              : [e.username, e.proxy_jump];
            const [jh, jp] = hPart.includes(":")
              ? hPart.split(":", 2)
              : [hPart, "22"];
            jumpHost = {
              host: jh,
              port: parseInt(jp, 10) || 22,
              username: uPart,
              auth_type: "private_key" as const,
              password: null,
              private_key_path: e.identity_file,
              passphrase: null,
              keep_existing_secrets: false,
            };
          }
        }
        return {
          id: null,
          name: e.alias,
          group: group.trim(),
          host: e.host,
          port: e.port,
          username: e.username,
          auth_type: "private_key",
          password: null,
          private_key_path: e.identity_file,
          passphrase: null,
          keep_existing_secrets: false,
          os_hint: "auto",
          enabled: true,
          jump_host: jumpHost,
        };
      });
      await onImport(inputs);
      onClose();
    } finally {
      setImporting(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card modal-import" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <div className="modal-title">
            <FileCode size={18} />
            <span>从 ~/.ssh/config 批量导入</span>
          </div>
          <button className="icon-btn" onClick={onClose}>
            <X size={18} />
          </button>
        </div>

        <div className="modal-body">
          {loading ? (
            <div className="import-empty">正在读取本机 ~/.ssh/config...</div>
          ) : entries.length === 0 ? (
            <div className="import-empty">
              未在当前用户的 <code>~/.ssh/config</code> 中发现可导入的主机配置。
            </div>
          ) : (
            <>
              <div className="import-toolbar">
                <span className="mono-muted">
                  发现 {entries.length} 个主机，已选择 {selected.size} 个
                </span>
                <label className="import-group-input">
                  <span>导入分组：</span>
                  <input
                    type="text"
                    value={group}
                    onChange={(e) => setGroup(e.target.value)}
                    placeholder="分组名称"
                  />
                </label>
              </div>
              <div className="import-list">
                {entries.map((entry) => {
                  const isSel = selected.has(entry.alias);
                  const exists = existingHosts.has(
                    `${entry.username}@${entry.host}:${entry.port}`
                  );
                  return (
                    <div
                      key={entry.alias}
                      className={`import-item ${isSel ? "selected" : ""}`}
                      onClick={() => toggle(entry.alias)}
                    >
                      <span className="import-check">
                        {isSel ? (
                          <CheckSquare size={16} color="#38bdf8" />
                        ) : (
                          <Square size={16} color="#64748b" />
                        )}
                      </span>
                      <div className="import-info">
                        <div className="import-alias">
                          <strong>{entry.alias}</strong>
                          {exists && (
                            <span className="exists-badge">已在列表中</span>
                          )}
                          {entry.proxy_jump && (
                            <span className="jump-badge">
                              <Route size={10} /> {entry.proxy_jump}
                            </span>
                          )}
                        </div>
                        <div className="mono-muted">
                          {entry.username}@{entry.host}:{entry.port}
                          {entry.identity_file
                            ? ` · 密钥: ${entry.identity_file}`
                            : ""}
                        </div>
                      </div>
                    </div>
                  );
                })}
              </div>
            </>
          )}

          <div className="modal-footer">
            <div />
            <div className="modal-footer-right">
              <button type="button" className="btn-ghost" onClick={onClose}>
                取消
              </button>
              <button
                type="button"
                className="btn-primary"
                disabled={importing || selected.size === 0}
                onClick={handleImport}
              >
                <Download size={14} />
                <span>
                  {importing ? "导入中..." : `导入选中的 ${selected.size} 台`}
                </span>
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
