// 앱 WebView2 를 CDP 로 조작하는 최소 드라이버(Node 내장 WebSocket). Spendlens e2e 와 같은 방식.
// 앱은 WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=<port> 로 띄운다.
import { spawn } from "node:child_process";
import { join } from "node:path";

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export async function launchApp(exe, { port = 9344, env = {}, profileDir }) {
  const child = spawn(exe, [], {
    env: {
      ...process.env,
      ...env,
      // 감속 모드: 성장 장면·애니메이션 없이 최종 상태로 바로 그린다(헤드리스와 같은 검증 조건)
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} --force-prefers-reduced-motion`,
      // 자기 프로필: 이미 떠 있는 Akasha 가 이 창을 가로채지 않게
      WEBVIEW2_USER_DATA_FOLDER: join(profileDir, "webview"),
    },
    stdio: "ignore",
  });
  let target;
  for (let i = 0; i < 80 && !target; i++) {
    await sleep(250);
    try {
      const list = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
      target = list.find((t) => t.type === "page" && t.url.includes("tauri.localhost"));
    } catch {
      /* 아직 안 뜸 */
    }
  }
  if (!target) {
    child.kill();
    throw new Error("WebView2 디버깅 포트가 열리지 않음");
  }
  const page = await connect(target.webSocketDebuggerUrl);
  return {
    page,
    async close() {
      page.ws.close();
      child.kill();
      await sleep(600);
    },
  };
}

async function connect(url) {
  const ws = new WebSocket(url);
  await new Promise((res, rej) => {
    ws.onopen = res;
    ws.onerror = rej;
  });
  let id = 0;
  const waiting = new Map();
  ws.onmessage = (m) => {
    const msg = JSON.parse(m.data);
    if (msg.id && waiting.has(msg.id)) {
      waiting.get(msg.id)(msg);
      waiting.delete(msg.id);
    }
  };
  const send = (method, params = {}) =>
    new Promise((res) => {
      const n = ++id;
      waiting.set(n, res);
      ws.send(JSON.stringify({ id: n, method, params }));
    });
  return {
    ws,
    async eval(expression) {
      const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
      if (r.result?.exceptionDetails) throw new Error(r.result.exceptionDetails.exception?.description ?? "evaluate 실패");
      return r.result?.result?.value;
    },
    async waitFor(expression, timeout = 10000) {
      const end = Date.now() + timeout;
      let last;
      while (Date.now() < end) {
        try {
          last = await this.eval(expression);
          if (last) return last;
        } catch (e) {
          last = e.message;
        }
        await sleep(100);
      }
      throw new Error(`시간 초과: ${expression} (마지막 값: ${JSON.stringify(last)})`);
    },
    async key(key, code = key) {
      for (const type of ["keyDown", "keyUp"]) await send("Input.dispatchKeyEvent", { type, key, code, windowsVirtualKeyCode: key === "Escape" ? 27 : key === "Backspace" ? 8 : 0 });
    },
    /** 파일 선택 창 없이 <input type=file> 에 파일을 넣는다(change 이벤트가 난다). */
    async setFiles(selector, files) {
      const doc = await send("DOM.getDocument", { depth: 0 });
      const q = await send("DOM.querySelector", { nodeId: doc.result.root.nodeId, selector });
      if (!q.result?.nodeId) throw new Error("입력 없음: " + selector);
      const r = await send("DOM.setFileInputFiles", { nodeId: q.result.nodeId, files });
      if (r.error) throw new Error(r.error.message);
    },
    async screenshot() {
      const r = await send("Page.captureScreenshot", { format: "png" });
      return Buffer.from(r.result.data, "base64");
    },
  };
}
