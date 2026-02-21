const { invoke } = window.__TAURI__.core;
const { open } = window.__TAURI__.shell;
const { listen } = window.__TAURI__.event;

// Listen for generation progress events
const STAGE_ORDER = ['searching', 'fetching', 'analyzing', 'generating'];

listen('generation-progress', (event) => {
  const { stage, message, status } = event.payload || {};
  console.log(`[진행] ${stage}: ${message} (${status})`);
  const progressText = document.getElementById('progressText');
  if (progressText && message) {
    progressText.textContent = message;
  }

  if (!stage) return;

  const currentIdx = STAGE_ORDER.indexOf(stage);

  STAGE_ORDER.forEach((s, i) => {
    const stepEl = document.getElementById(`step-${s}`);
    if (!stepEl) return;

    if (stage === 'done') {
      // 완료 시: error가 아닌 단계만 done으로 변경
      if (!stepEl.classList.contains('error')) {
        stepEl.classList.remove('active', 'skipped');
        stepEl.classList.add('done');
      }
    } else if (s === stage) {
      // 현재 단계
      stepEl.classList.remove('active', 'done', 'skipped');
      if (status === 'success') {
        stepEl.classList.add('done');
      } else if (status === 'error') {
        stepEl.classList.add('error');
      } else {
        stepEl.classList.add('active');
      }
    } else if (i > currentIdx) {
      // 아직 도달하지 않은 단계는 건드리지 않음
    }
  });
});

// Listen for analysis streaming chunks
listen('analysis-chunk', (event) => {
  console.log(`[분석 스트림] ${(event.payload || '').length}자 수신`);
  const streamPreview = document.getElementById('streamPreview');
  const streamBody = document.getElementById('streamBody');
  const streamLabel = document.querySelector('.stream-label');
  if (!streamPreview || !streamBody) return;

  streamPreview.classList.remove('hidden');
  if (streamLabel) streamLabel.textContent = '경쟁 분석 중...';
  streamBody.textContent = event.payload || '';
  streamBody.scrollTop = streamBody.scrollHeight;
});

// Listen for generation streaming chunks
listen('generation-chunk', (event) => {
  console.log(`[생성 스트림] ${(event.payload || '').length}자 수신`);
  const streamPreview = document.getElementById('streamPreview');
  const streamBody = document.getElementById('streamBody');
  const streamLabel = document.querySelector('.stream-label');
  if (!streamPreview || !streamBody) return;

  streamPreview.classList.remove('hidden');
  if (streamLabel) streamLabel.textContent = '콘텐츠 생성 중...';
  streamBody.textContent = event.payload || '';
  streamBody.scrollTop = streamBody.scrollHeight;
});

function resetProgressSteps() {
  STAGE_ORDER.forEach(s => {
    const stepEl = document.getElementById(`step-${s}`);
    if (stepEl) stepEl.classList.remove('active', 'done', 'skipped', 'error');
  });
  const progressText = document.getElementById('progressText');
  if (progressText) progressText.textContent = '준비 중...';
  const streamPreview = document.getElementById('streamPreview');
  const streamBody = document.getElementById('streamBody');
  if (streamPreview) streamPreview.classList.add('hidden');
  if (streamBody) streamBody.textContent = '';
}

let currentPage = 'generate';
let currentContentId = null;
let historyPage = 1;
const ITEMS_PER_PAGE = 10;

// Navigation
document.querySelectorAll('.nav-btn').forEach(btn => {
  btn.addEventListener('click', () => {
    navigateTo(btn.dataset.page);
  });
});

function navigateTo(page) {
  currentPage = page;

  document.querySelectorAll('.nav-btn').forEach(b => b.classList.remove('active'));
  const activeBtn = document.querySelector(`.nav-btn[data-page="${page}"]`);
  if (activeBtn) activeBtn.classList.add('active');

  document.querySelectorAll('.page').forEach(p => p.classList.remove('active'));
  document.getElementById(`page-${page}`).classList.add('active');

  if (page === 'history') {
    loadHistory();
  }
  if (page === 'settings') {
    loadApiKeyInfo();
  }
}

// API Status
async function checkApiStatus() {
  try {
    const hasKey = await invoke('get_api_key_status');
    const statusEl = document.getElementById('apiStatus');
    if (hasKey) {
      statusEl.innerHTML = '<span class="status-dot online"></span> API 연결됨';
    } else {
      statusEl.innerHTML = '<span class="status-dot offline"></span> API 키 미설정';
    }
  } catch (e) {
    console.error('API status check failed:', e);
  }
}

// Generate Content
async function handleGenerate() {
  const keyword = document.getElementById('keyword').value.trim();
  if (!keyword) {
    showToast('키워드를 입력해주세요.', 'error');
    return;
  }

  const promotionContent = document.getElementById('promotionContent').value.trim() || null;
  if (!promotionContent) {
    showToast('홍보할 서비스/제품 정보를 입력해주세요.', 'error');
    return;
  }

  const additionalPrompt = document.getElementById('additionalPrompt').value.trim() || null;
  const includeImages = document.getElementById('includeImages').checked;
  const btn = document.getElementById('generateBtn');
  const loading = document.getElementById('generateLoading');
  const preview = document.getElementById('resultPreview');

  btn.disabled = true;
  loading.classList.remove('hidden');
  preview.classList.add('hidden');
  resetProgressSteps();

  try {
    console.log(`[생성 시작] 키워드: "${keyword}", 홍보: "${promotionContent}", 추가 프롬프트: ${additionalPrompt ? `"${additionalPrompt}"` : '없음'}`);
    const startTime = performance.now();
    const content = await invoke('generate_content', {
      keyword,
      promotionContent,
      additionalPrompt,
      includeImages,
    });
    console.log(`[생성 완료] ${((performance.now() - startTime) / 1000).toFixed(1)}초 소요, 제목: "${content.title}"`);

    currentContentId = content.id;
    document.getElementById('resultTitle').textContent = content.title;
    document.getElementById('resultBody').innerHTML = renderMarkdown(content.body);
    preview.classList.remove('hidden');
    document.getElementById('streamPreview').classList.add('hidden');
    showToast('콘텐츠가 성공적으로 생성되었습니다!', 'success');
  } catch (e) {
    console.error(`[생성 실패]`, e);
    showToast(`생성 실패: ${e}`, 'error');
    document.getElementById('streamPreview').classList.add('hidden');
  } finally {
    btn.disabled = false;
    loading.classList.add('hidden');
  }
}

// Copy Content
function copyContent() {
  const title = document.getElementById('resultTitle').textContent;
  const body = document.getElementById('resultBody').innerText;
  navigator.clipboard.writeText(`# ${title}\n\n${body}`).then(() => {
    showToast('클립보드에 복사되었습니다.', 'success');
  });
}

// History
async function loadHistory() {
  const listEl = document.getElementById('contentList');
  const emptyEl = document.getElementById('emptyState');
  const paginationEl = document.getElementById('pagination');

  try {
    const result = await invoke('list_contents', {
      page: historyPage,
      limit: ITEMS_PER_PAGE,
    });

    if (result.total === 0) {
      listEl.innerHTML = '';
      paginationEl.innerHTML = '';
      emptyEl.classList.remove('hidden');
      return;
    }

    emptyEl.classList.add('hidden');
    listEl.innerHTML = result.contents.map(c => `
      <div class="content-card" onclick="viewDetail(${c.id})">
        <div class="content-card-header">
          <span class="content-card-title">${escapeHtml(c.title)}</span>
          <span class="content-card-keyword">${escapeHtml(c.keyword)}</span>
        </div>
        <div class="content-card-meta">
          <span>${c.model}</span>
          <span>${formatDate(c.created_at)}</span>
        </div>
        <div class="content-card-actions">
          <button class="btn btn-sm btn-danger" onclick="event.stopPropagation(); handleDelete(${c.id})">삭제</button>
        </div>
      </div>
    `).join('');

    // Pagination
    const totalPages = Math.ceil(result.total / ITEMS_PER_PAGE);
    if (totalPages > 1) {
      let paginationHtml = '';
      paginationHtml += `<button ${historyPage <= 1 ? 'disabled' : ''} onclick="goToPage(${historyPage - 1})">이전</button>`;
      for (let i = 1; i <= totalPages; i++) {
        paginationHtml += `<button class="${i === historyPage ? 'active' : ''}" onclick="goToPage(${i})">${i}</button>`;
      }
      paginationHtml += `<button ${historyPage >= totalPages ? 'disabled' : ''} onclick="goToPage(${historyPage + 1})">다음</button>`;
      paginationEl.innerHTML = paginationHtml;
    } else {
      paginationEl.innerHTML = '';
    }
  } catch (e) {
    showToast(`이력 로드 실패: ${e}`, 'error');
  }
}

function goToPage(page) {
  historyPage = page;
  loadHistory();
}

// Detail View
async function viewDetail(id) {
  navigateTo('detail');

  const detailEl = document.getElementById('detailContent');
  const feedbackEl = document.getElementById('feedbackSection');

  try {
    const data = await invoke('get_content', { id });

    detailEl.innerHTML = `
      <h3 class="detail-title">${escapeHtml(data.title)}</h3>
      <div class="detail-meta">
        <span>키워드: <strong>${escapeHtml(data.keyword)}</strong></span>
        ${data.promotion ? `<span>홍보: <strong>${escapeHtml(data.promotion)}</strong></span>` : ''}
        <span>모델: ${data.model}</span>
        <span>${formatDate(data.created_at)}</span>
      </div>
      <div class="detail-actions">
        <button class="btn btn-sm" onclick="copyDetailContent()">본문 복사</button>
        <button class="btn btn-sm btn-danger" onclick="handleDelete(${data.id})">삭제</button>
      </div>
      <div class="detail-body markdown-body">${renderMarkdown(data.body)}</div>
    `;

    // Store for copy
    window._detailData = data;

    // Feedback section
    let feedbackHtml = `
      <h4 class="feedback-title">피드백</h4>
      <div class="feedback-buttons">
        <button class="feedback-btn" onclick="submitFeedback(${data.id}, true)">&#128077; 좋아요</button>
        <button class="feedback-btn" onclick="submitFeedback(${data.id}, false)">&#128078; 별로에요</button>
      </div>
      <textarea class="feedback-comment" id="feedbackComment" rows="2" placeholder="의견을 남겨주세요 (선택)"></textarea>
      <button class="btn btn-primary btn-sm" onclick="submitFeedbackWithComment(${data.id})">피드백 전송</button>
    `;

    if (data.feedbacks && data.feedbacks.length > 0) {
      feedbackHtml += '<div class="feedback-list"><h5>이전 피드백</h5>';
      feedbackHtml += data.feedbacks.map(f => `
        <div class="feedback-item">
          <div class="feedback-item-header">
            <span>${f.is_positive ? '&#128077; 좋아요' : '&#128078; 별로에요'}</span>
            <span>${formatDate(f.created_at)}</span>
          </div>
          ${f.comment ? `<div class="feedback-item-comment">${escapeHtml(f.comment)}</div>` : ''}
        </div>
      `).join('');
      feedbackHtml += '</div>';
    }

    feedbackEl.innerHTML = feedbackHtml;
  } catch (e) {
    showToast(`콘텐츠 로드 실패: ${e}`, 'error');
  }
}

function copyDetailContent() {
  if (window._detailData) {
    const text = `# ${window._detailData.title}\n\n${window._detailData.body}`;
    navigator.clipboard.writeText(text).then(() => {
      showToast('클립보드에 복사되었습니다.', 'success');
    });
  }
}

// Feedback
let selectedFeedbackPositive = null;

async function submitFeedback(contentId, isPositive) {
  selectedFeedbackPositive = isPositive;
  const comment = document.getElementById('feedbackComment')?.value.trim() || null;

  try {
    await invoke('add_feedback', {
      contentId,
      isPositive,
      comment,
    });
    showToast('피드백이 저장되었습니다.', 'success');
    viewDetail(contentId);
  } catch (e) {
    showToast(`피드백 저장 실패: ${e}`, 'error');
  }
}

async function submitFeedbackWithComment(contentId) {
  const comment = document.getElementById('feedbackComment')?.value.trim() || null;
  if (!comment && selectedFeedbackPositive === null) {
    showToast('좋아요 또는 별로에요를 먼저 선택해주세요.', 'error');
    return;
  }
  const isPositive = selectedFeedbackPositive !== null ? selectedFeedbackPositive : true;
  await submitFeedback(contentId, isPositive);
}

// Delete
async function handleDelete(id) {
  if (!confirm('이 콘텐츠를 삭제하시겠습니까?')) return;

  try {
    await invoke('delete_content', { id });
    showToast('콘텐츠가 삭제되었습니다.', 'success');
    if (currentPage === 'detail') {
      navigateTo('history');
    } else {
      loadHistory();
    }
  } catch (e) {
    showToast(`삭제 실패: ${e}`, 'error');
  }
}

// Settings
async function handleSetApiKey() {
  const key = document.getElementById('apiKeyInput').value.trim();
  if (!key) {
    showToast('API 키를 입력해주세요.', 'error');
    return;
  }

  try {
    await invoke('set_api_key', { key });
    document.getElementById('apiKeyInput').value = '';
    showToast('API 키가 저장되었습니다.', 'success');
    checkApiStatus();
    loadApiKeyInfo();
  } catch (e) {
    showToast(`API 키 저장 실패: ${e}`, 'error');
  }
}

// Load API Key Info
let keyRevealed = false;

async function loadApiKeyInfo() {
  try {
    const masked = await invoke('get_api_key_masked');
    const infoEl = document.getElementById('currentKeyInfo');
    const textEl = document.getElementById('currentKeyText');
    const toggleBtn = infoEl.querySelector('.btn-toggle-key');
    if (masked) {
      textEl.textContent = `현재 저장된 키: ${masked}`;
      toggleBtn.textContent = '보기';
      keyRevealed = false;
      infoEl.classList.remove('hidden');
    } else {
      infoEl.classList.add('hidden');
    }
  } catch (e) {
    console.error('Failed to load API key info:', e);
  }
}

async function toggleKeyVisibility() {
  const textEl = document.getElementById('currentKeyText');
  const toggleBtn = document.querySelector('.btn-toggle-key');

  if (keyRevealed) {
    const masked = await invoke('get_api_key_masked');
    textEl.textContent = `현재 저장된 키: ${masked}`;
    toggleBtn.textContent = '보기';
    keyRevealed = false;
  } else {
    const fullKey = await invoke('get_api_key');
    if (fullKey) {
      textEl.textContent = `현재 저장된 키: ${fullKey}`;
      toggleBtn.textContent = '숨기기';
      keyRevealed = true;
    }
  }
}

// External links
async function openExternal(url) {
  try {
    await open(url);
  } catch (e) {
    window.open(url, '_blank');
  }
}

// Utils
function escapeHtml(text) {
  const div = document.createElement('div');
  div.textContent = text;
  return div.innerHTML;
}

function renderMarkdown(text) {
  if (!text) return '';
  // Simple markdown renderer
  let html = escapeHtml(text);

  // Headers
  html = html.replace(/^### (.+)$/gm, '<h3>$1</h3>');
  html = html.replace(/^## (.+)$/gm, '<h2>$1</h2>');
  html = html.replace(/^# (.+)$/gm, '<h1>$1</h1>');

  // Bold and italic
  html = html.replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>');
  html = html.replace(/\*(.+?)\*/g, '<em>$1</em>');

  // Lists
  html = html.replace(/^- (.+)$/gm, '<li>$1</li>');
  html = html.replace(/^(\d+)\. (.+)$/gm, '<li>$2</li>');

  // Wrap consecutive <li> in <ul>
  html = html.replace(/((?:<li>.*<\/li>\n?)+)/g, '<ul>$1</ul>');

  // Blockquotes
  html = html.replace(/^&gt; (.+)$/gm, '<blockquote>$1</blockquote>');

  // Line breaks and paragraphs
  html = html.replace(/\n\n/g, '</p><p>');
  html = '<p>' + html + '</p>';

  // Clean up empty paragraphs
  html = html.replace(/<p>\s*<\/p>/g, '');
  html = html.replace(/<p>\s*(<h[1-3]>)/g, '$1');
  html = html.replace(/(<\/h[1-3]>)\s*<\/p>/g, '$1');
  html = html.replace(/<p>\s*(<ul>)/g, '$1');
  html = html.replace(/(<\/ul>)\s*<\/p>/g, '$1');
  html = html.replace(/<p>\s*(<blockquote>)/g, '$1');
  html = html.replace(/(<\/blockquote>)\s*<\/p>/g, '$1');

  // Image placeholders [이미지:prompt]
  html = html.replace(/\[이미지:([^\]]+)\]/g, '<div class="image-placeholder"><span class="image-placeholder-icon">&#128247;</span><span class="image-placeholder-text">$1</span></div>');

  // HTML comments (meta description)
  html = html.replace(/&lt;!-- meta: (.+?) --&gt;/g, '<div class="meta-desc" style="background:#f0f9ff;padding:12px;border-radius:6px;margin-bottom:16px;font-size:13px;color:#475569;"><strong>Meta Description:</strong> $1</div>');

  return html;
}

function formatDate(dateStr) {
  if (!dateStr) return '';
  const d = new Date(dateStr + 'Z');
  return d.toLocaleDateString('ko-KR', {
    year: 'numeric',
    month: 'long',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}

function showToast(message, type = 'info') {
  const toast = document.getElementById('toast');
  toast.textContent = message;
  toast.className = `toast ${type}`;
  toast.classList.remove('hidden');
  setTimeout(() => {
    toast.classList.add('hidden');
  }, 3000);
}

// === Debug Functions ===

function debugSetOutput(text) {
  const el = document.getElementById('debugOutput');
  if (el) el.textContent = typeof text === 'string' ? text : JSON.stringify(text, null, 2);
}

async function debugSearch() {
  const keyword = document.getElementById('debugKeyword').value.trim();
  if (!keyword) { showToast('키워드를 입력해주세요.', 'error'); return; }

  debugSetOutput('검색 중...');
  console.log(`[디버그] 검색 시작: "${keyword}"`);
  const start = performance.now();

  try {
    const result = await invoke('debug_search', { keyword });
    const elapsed = ((performance.now() - start) / 1000).toFixed(1);
    console.log(`[디버그] 검색 완료: ${result.results_count}건, ${elapsed}초`);
    console.table(result.results.map(r => ({ title: r.title, url: r.url })));
    debugSetOutput(`검색 완료 (${elapsed}초, ${result.results_count}건)\n\n${JSON.stringify(result, null, 2)}`);
  } catch (e) {
    console.error('[디버그] 검색 실패:', e);
    debugSetOutput(`검색 실패: ${e}`);
  }
}

async function debugFetch() {
  const keyword = document.getElementById('debugKeyword').value.trim();
  if (!keyword) { showToast('키워드를 입력해주세요.', 'error'); return; }

  debugSetOutput('검색 후 페이지 수집 중...');
  console.log(`[디버그] 페이지 수집 시작: "${keyword}"`);
  const start = performance.now();

  try {
    // First search, then fetch
    const searchResult = await invoke('debug_search', { keyword });
    const urls = searchResult.results.slice(0, 3).map(r => r.url);
    console.log(`[디버그] 수집 대상 URL:`, urls);

    const result = await invoke('debug_fetch', { urls });
    const elapsed = ((performance.now() - start) / 1000).toFixed(1);
    console.log(`[디버그] 페이지 수집 완료: ${result.fetched_count}건, ${elapsed}초`);
    result.pages.forEach(p => {
      console.log(`  - ${p.title} (${p.url}), 헤딩 ${p.headings.length}개, 본문 ${p.body_text.length}자`);
    });
    debugSetOutput(`페이지 수집 완료 (${elapsed}초, ${result.fetched_count}건)\n\n${JSON.stringify(result, null, 2)}`);
  } catch (e) {
    console.error('[디버그] 페이지 수집 실패:', e);
    debugSetOutput(`페이지 수집 실패: ${e}`);
  }
}

async function debugAnalyze() {
  const keyword = document.getElementById('debugKeyword').value.trim();
  if (!keyword) { showToast('키워드를 입력해주세요.', 'error'); return; }

  debugSetOutput('검색 → 수집 → 분석 진행 중...');
  console.log(`[디버그] 전체 분석 시작: "${keyword}"`);
  const start = performance.now();

  try {
    const result = await invoke('debug_analyze', { keyword });
    const elapsed = ((performance.now() - start) / 1000).toFixed(1);
    console.log(`[디버그] 분석 완료 (${elapsed}초), 결과 길이: ${result.length}자`);
    debugSetOutput(`분석 완료 (${elapsed}초)\n\n${result}`);
  } catch (e) {
    console.error('[디버그] 분석 실패:', e);
    debugSetOutput(`분석 실패: ${e}`);
  }
}

// Init
checkApiStatus();
