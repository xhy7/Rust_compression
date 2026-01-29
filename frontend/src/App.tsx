import { useState, useRef } from 'react'
import './App.css'

// 压缩工具前端应用
function App() {
  // 状态管理
  const [file, setFile] = useState<File | null>(null)
  const [operation, setOperation] = useState<'compress' | 'decompress'>('compress')
  const [compressionLevel, setCompressionLevel] = useState<number>(6)
  const [threads, setThreads] = useState<number>(0)
  const [isProcessing, setIsProcessing] = useState<boolean>(false)
  const [progress, setProgress] = useState<number>(0)
  const [result, setResult] = useState<{
    url: string
    filename: string
    originalSize: number
    processedSize: number
  } | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [isDragging, setIsDragging] = useState<boolean>(false)

  // 引用
  const fileInputRef = useRef<HTMLInputElement>(null)

  // 处理文件上传
  const handleFileChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const selectedFile = e.target.files?.[0]
    if (selectedFile) {
      setFile(selectedFile)
      setError(null)
      setResult(null)
    }
  }

  // 处理拖放事件
  const handleDragOver = (e: React.DragEvent<HTMLDivElement>) => {
    e.preventDefault()
    setIsDragging(true)
  }

  const handleDragLeave = () => {
    setIsDragging(false)
  }

  const handleDrop = (e: React.DragEvent<HTMLDivElement>) => {
    e.preventDefault()
    setIsDragging(false)
    
    const droppedFile = e.dataTransfer.files?.[0]
    if (droppedFile) {
      setFile(droppedFile)
      setError(null)
      setResult(null)
    }
  }

  // 处理压缩/解压缩操作
  const handleProcess = async () => {
    if (!file) {
      setError('请选择一个文件')
      return
    }

    setIsProcessing(true)
    setProgress(0)
    setError(null)
    setResult(null)

    try {
      // 创建FormData
      const formData = new FormData()
      formData.append('file', file)
      
      if (operation === 'compress') {
        formData.append('level', compressionLevel.toString())
        formData.append('threads', threads.toString())
      }

      // 模拟进度更新
      const progressInterval = setInterval(() => {
        setProgress(prev => {
          if (prev >= 90) {
            clearInterval(progressInterval)
            return prev
          }
          return prev + 5
        })
      }, 200)

      // 发送请求到后端
      const response = await fetch(
        `/api/${operation}`,
        {
          method: 'POST',
          body: formData,
        }
      )

      clearInterval(progressInterval)

      if (!response.ok) {
        const errorData = await response.json()
        throw new Error(errorData.error || `操作失败: ${response.status}`)
      }

      // 获取响应头信息
      const originalSize = parseInt(response.headers.get('X-Original-Size') || '0')
      const processedSize = parseInt(response.headers.get('X-Compressed-Size') || response.headers.get('X-Decompressed-Size') || '0')
      const contentDisposition = response.headers.get('Content-Disposition') || ''
      const filenameMatch = contentDisposition.match(/filename="([^"]+)"/)
      const filename = filenameMatch ? filenameMatch[1] : `${file.name}.${operation === 'compress' ? 'bin' : 'out'}`

      // 读取响应数据
      const blob = await response.blob()
      const url = URL.createObjectURL(blob)

      setResult({
        url,
        filename,
        originalSize,
        processedSize,
      })
      setProgress(100)
    } catch (err) {
      setError(err instanceof Error ? err.message : '操作失败')
      setProgress(0)
    } finally {
      setIsProcessing(false)
    }
  }

  // 处理下载
  const handleDownload = () => {
    if (!result) return

    const link = document.createElement('a')
    link.href = result.url
    link.download = result.filename
    document.body.appendChild(link)
    link.click()
    document.body.removeChild(link)
  }

  // 处理重置
  const handleReset = () => {
    setFile(null)
    setOperation('compress')
    setCompressionLevel(6)
    setThreads(0)
    setProgress(0)
    setResult(null)
    setError(null)
    if (fileInputRef.current) {
      fileInputRef.current.value = ''
    }
  }

  // 计算压缩率
  const getCompressionRatio = () => {
    if (!result) return 0
    return (result.processedSize / result.originalSize) * 100
  }

  return (
    <div className="min-h-screen">
      {/* 头部 */}
      <header>
        <div className="container">
          <h1>Rust 压缩工具</h1>
          <p>高效的文件压缩与解压缩</p>
        </div>
      </header>

      {/* 主要内容 */}
      <main>
        <div className="container">
          <div className="max-w-4xl mx-auto">
            {/* 操作选择 */}
            <div className="card mb-8">
              <div style={{ display: 'flex', flexDirection: 'column', gap: '1rem' }}>
                <div style={{ display: 'flex', flexDirection: 'row', gap: '1rem' }}>
                  <button
                    className={`btn ${operation === 'compress' ? 'btn-primary' : 'btn-outline'}`}
                    style={{ flex: 1 }}
                    onClick={() => setOperation('compress')}
                  >
                    压缩文件
                  </button>
                  <button
                    className={`btn ${operation === 'decompress' ? 'btn-secondary' : 'btn-outline'}`}
                    style={{ flex: 1 }}
                    onClick={() => setOperation('decompress')}
                  >
                    解压缩文件
                  </button>
                </div>
              </div>
            </div>

            {/* 文件上传 */}
            <div className={`card mb-8`} style={{ border: isDragging ? '2px solid var(--primary)' : 'none' }}>
              <h2 style={{ fontSize: '1.25rem', fontWeight: '600', marginBottom: '1rem' }}>文件上传</h2>
              
              <div
                style={{
                  border: '2px dashed var(--gray-300)',
                  borderRadius: '0.75rem',
                  padding: '2rem',
                  textAlign: 'center',
                  cursor: 'pointer',
                  transition: 'all 0.2s ease'
                }}
                onDragOver={handleDragOver}
                onDragLeave={handleDragLeave}
                onDrop={handleDrop}
                onClick={() => fileInputRef.current?.click()}
              >
                <input
                  ref={fileInputRef}
                  type="file"
                  style={{ display: 'none' }}
                  onChange={handleFileChange}
                />
                {file ? (
                  <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', gap: '1rem' }}>
                    <div style={{ backgroundColor: '#dbeafe', padding: '0.75rem', borderRadius: '9999px' }}>
                      <svg xmlns="http://www.w3.org/2000/svg" width="40" height="40" fill="none" viewBox="0 0 24 24" stroke="currentColor" style={{ color: 'var(--primary)' }}>
                        <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M12 6.253v13m0-13C10.832 5.477 9.246 5 7.5 5S4.168 5.477 3 6.253v13C4.168 18.477 5.754 18 7.5 18s3.332.477 4.5 1.253m0-13C13.168 5.477 14.754 5 16.5 5c1.746 0 3.332.477 4.5 1.253v13C19.832 18.477 18.246 18 16.5 18c-1.746 0-3.332.477-4.5 1.253" />
                      </svg>
                    </div>
                    <div style={{ textAlign: 'left' }}>
                      <p style={{ fontWeight: '500' }}>{file.name}</p>
                      <p style={{ fontSize: '0.875rem', color: 'var(--gray-500)' }}>
                        {Math.round(file.size / 1024)} KB
                      </p>
                    </div>
                  </div>
                ) : (
                  <>
                    <svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" fill="none" viewBox="0 0 24 24" stroke="currentColor" style={{ color: 'var(--gray-400)', margin: '0 auto 1rem' }}>
                      <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M7 16a4 4 0 01-.88-7.903A5 5 0 1115.9 6L16 6a5 5 0 011 9.9M15 13l-3-3m0 0l-3 3m3-3v12" />
                    </svg>
                    <p style={{ color: 'var(--gray-600)' }}>点击或拖放文件到此处</p>
                    <p style={{ fontSize: '0.875rem', color: 'var(--gray-500)', marginTop: '0.5rem' }}>
                      支持任意文件类型，最大 1GB
                    </p>
                  </>
                )}
              </div>
            </div>

            {/* 参数设置 */}
            {operation === 'compress' && (
              <div className="card mb-8">
                <h2 style={{ fontSize: '1.25rem', fontWeight: '600', marginBottom: '1rem' }}>压缩参数</h2>
                <div style={{ display: 'grid', gridTemplateColumns: '1fr', gap: '1.5rem' }}>
                  <div>
                    <label style={{ display: 'block', fontSize: '0.875rem', fontWeight: '500', color: 'var(--gray-700)', marginBottom: '0.5rem' }}>
                      压缩级别 (1-9)
                    </label>
                    <input
                      type="range"
                      min="1"
                      max="9"
                      value={compressionLevel}
                      onChange={(e) => setCompressionLevel(parseInt(e.target.value))}
                      style={{ width: '100%', height: '0.5rem', backgroundColor: 'var(--gray-200)', borderRadius: '9999px', appearance: 'none', cursor: 'pointer' }}
                    />
                    <div style={{ display: 'flex', justifyContent: 'space-between', marginTop: '0.5rem' }}>
                      <span style={{ fontSize: '0.875rem', color: 'var(--gray-500)' }}>快速</span>
                      <span style={{ fontSize: '0.875rem', fontWeight: '500' }}>{compressionLevel}</span>
                      <span style={{ fontSize: '0.875rem', color: 'var(--gray-500)' }}>压缩率高</span>
                    </div>
                  </div>
                  <div>
                    <label style={{ display: 'block', fontSize: '0.875rem', fontWeight: '500', color: 'var(--gray-700)', marginBottom: '0.5rem' }}>
                      线程数 (0 = 自动)
                    </label>
                    <input
                      type="number"
                      min="0"
                      value={threads}
                      onChange={(e) => setThreads(parseInt(e.target.value) || 0)}
                      className="input"
                    />
                    <p style={{ fontSize: '0.875rem', color: 'var(--gray-500)', marginTop: '0.5rem' }}>
                      设置为 0 时使用 CPU 核心数
                    </p>
                  </div>
                </div>
              </div>
            )}

            {/* 操作按钮 */}
            <div style={{ display: 'flex', flexDirection: 'column', gap: '1rem', marginBottom: '2rem' }}>
              <div style={{ display: 'flex', gap: '1rem' }}>
                <button
                  className={`btn btn-primary`}
                  style={{ flex: 1 }}
                  onClick={handleProcess}
                  disabled={!file || isProcessing}
                >
                  {isProcessing ? (
                    <>
                      <svg style={{ animation: 'spin 1s linear infinite', marginRight: '0.5rem' }} xmlns="http://www.w3.org/2000/svg" width="16" height="16" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                        <circle className="opacity-25" cx="12" cy="12" r="10" stroke="currentColor" strokeWidth="4"></circle>
                        <path className="opacity-75" fill="currentColor" d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4zm2 5.291A7.962 7.962 0 014 12H0c0 3.042 1.135 5.824 3 7.938l3-2.647z"></path>
                      </svg>
                      处理中...
                    </>
                  ) : (
                    operation === 'compress' ? '开始压缩' : '开始解压缩'
                  )}
                </button>
                <button
                  className="btn btn-outline"
                  style={{ flex: 1 }}
                  onClick={handleReset}
                  disabled={isProcessing}
                >
                  重置
                </button>
              </div>
            </div>

            {/* 进度显示 */}
            {isProcessing && (
              <div className="card mb-8">
                <h2 style={{ fontSize: '1.25rem', fontWeight: '600', marginBottom: '1rem' }}>处理进度</h2>
                <div className="progress-bar mb-2">
                  <div 
                    className="progress-fill" 
                    style={{ width: `${progress}%` }}
                  ></div>
                </div>
                <p style={{ textAlign: 'center', color: 'var(--gray-600)' }}>
                  {progress}%
                </p>
              </div>
            )}

            {/* 错误信息 */}
            {error && (
              <div className="error-message mb-8">
                <p>
                  <svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" fill="none" viewBox="0 0 24 24" stroke="currentColor" style={{ display: 'inline', marginRight: '0.5rem' }}>
                    <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-2.5L13.732 4c-.77-.833-1.694-.833-2.664 0L3.34 16.5c-.77.833.192 2.5 1.732 2.5z" />
                  </svg>
                  {error}
                </p>
              </div>
            )}

            {/* 结果显示 */}
            {result && (
              <div className="card mb-8">
                <h2 style={{ fontSize: '1.25rem', fontWeight: '600', marginBottom: '1rem' }}>处理结果</h2>
                <div style={{ display: 'flex', flexDirection: 'column', gap: '1rem' }}>
                  <div className="result-info">
                    <span>原始文件名:</span>
                    <span>{file?.name}</span>
                  </div>
                  <div className="result-info">
                    <span>原始大小:</span>
                    <span>{Math.round(result.originalSize / 1024)} KB</span>
                  </div>
                  <div className="result-info">
                    <span>
                      {operation === 'compress' ? '压缩后大小:' : '解压缩后大小:'}
                    </span>
                    <span>{Math.round(result.processedSize / 1024)} KB</span>
                  </div>
                  {operation === 'compress' && (
                    <div className="result-info">
                      <span>压缩率:</span>
                      <span>{getCompressionRatio().toFixed(1)}%</span>
                    </div>
                  )}
                  <div style={{ paddingTop: '1rem', borderTop: '1px solid var(--gray-200)' }}>
                    <button
                      className="btn btn-primary"
                      style={{ width: '100%' }}
                      onClick={handleDownload}
                    >
                      下载结果
                    </button>
                    <p style={{ textAlign: 'center', fontSize: '0.875rem', color: 'var(--gray-500)', marginTop: '0.5rem' }}>
                      文件名: {result.filename}
                    </p>
                  </div>
                </div>
              </div>
            )}
          </div>
        </div>
      </main>

      {/* 页脚 */}
      <footer>
        <div className="container">
          <div style={{ textAlign: 'center' }}>
            <p>Rust 压缩工具 &copy; 2026</p>
            <p style={{ fontSize: '0.875rem', color: 'var(--gray-400)', marginTop: '0.5rem' }}>
              基于 LZ77 算法的高效文件压缩
            </p>
          </div>
        </div>
      </footer>
    </div>
  )
}

export default App
