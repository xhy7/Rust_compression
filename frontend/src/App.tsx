import { useState, useRef, useEffect } from 'react'
import './App.css'

// 压缩工具前端应用
function App() {
  // 状态管理
  const [files, setFiles] = useState<File[]>([])
  const [operation, setOperation] = useState<'compress' | 'decompress' | 'compress-folder' | 'decompress-folder'>('compress')
  const [compressionLevel, setCompressionLevel] = useState<number>(6)
  const [threads, setThreads] = useState<number>(0)
  const [isProcessing, setIsProcessing] = useState<boolean>(false)
  const [progress, setProgress] = useState<number>(0)
  const [processingStatus, setProcessingStatus] = useState<string>('')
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
  const folderInputRef = useRef<HTMLInputElement>(null)

  // 在组件挂载后设置 webkitdirectory 属性
  useEffect(() => {
    if (folderInputRef.current) {
      // 使用类型断言来避免 TypeScript 类型错误
      const input = folderInputRef.current as any
      input.webkitdirectory = true
      input.directory = true
      input.multiple = true
    }
  }, [])

  // 处理文件上传
  const handleFileChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const selectedFiles = Array.from(e.target.files || [])
    
    // 检查文件数量，仅允许选择单个文件
    if (selectedFiles.length > 1) {
      setError('请选择单个文件')
      setFiles([])
      return
    }
    
    if (selectedFiles.length === 1) {
      // 对于解压缩操作，检查文件类型
      if (operation === 'decompress' || operation === 'decompress-folder') {
        const file = selectedFiles[0]
        const fileName = file.name.toLowerCase()
        
        // 仅允许 .zip 和 .folzh 格式文件
        if (!fileName.endsWith('.zip') && !fileName.endsWith('.folzh')) {
          setError('仅支持 .zip 和 .folzh 格式的文件')
          setFiles([])
          return
        }
      }
      
      setFiles(selectedFiles)
      setError(null)
      setResult(null)
    }
  }

  // 处理文件夹上传
  const handleFolderChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const selectedFiles = Array.from(e.target.files || [])
    if (selectedFiles.length > 0) {
      // 文件夹上传时，FileList 包含文件夹内的所有文件
      setFiles(selectedFiles)
      setError(null)
      setResult(null)
      
      // 显示上传的文件数量
      console.log(`文件夹上传: 共 ${selectedFiles.length} 个文件`)
      selectedFiles.forEach(file => {
        console.log(`- ${file.webkitRelativePath || file.name} (${Math.round(file.size / 1024)} KB)`)
      })
    }
  }

  // 处理文件夹拖放
  const handleFolderDrop = (e: React.DragEvent<HTMLDivElement>) => {
    e.preventDefault()
    setIsDragging(false)
    
    const items = e.dataTransfer.items
    const files = Array.from(items)
      .filter(item => item.kind === 'file')
      .map(item => item.getAsFile())
      .filter((file): file is File => file !== null)
    
    if (files.length > 0) {
      setFiles(files)
      setError(null)
      setResult(null)
      
      // 显示上传的文件数量
      console.log(`文件夹拖放: 共 ${files.length} 个文件`)
      files.forEach(file => {
        console.log(`- ${file.webkitRelativePath || file.name} (${Math.round(file.size / 1024)} KB)`)
      })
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
    
    const droppedFiles = Array.from(e.dataTransfer.files || [])
    
    // 检查文件数量，仅允许选择单个文件
    if (droppedFiles.length > 1) {
      setError('请选择单个文件')
      setFiles([])
      return
    }
    
    if (droppedFiles.length === 1) {
      // 对于解压缩操作，检查文件类型
      if (operation === 'decompress' || operation === 'decompress-folder') {
        const file = droppedFiles[0]
        const fileName = file.name.toLowerCase()
        
        // 仅允许 .zip 和 .folzh 格式文件
        if (!fileName.endsWith('.zip') && !fileName.endsWith('.folzh')) {
          setError('仅支持 .zip 和 .folzh 格式的文件')
          setFiles([])
          return
        }
      }
      
      setFiles(droppedFiles)
      setError(null)
      setResult(null)
    }
  }

  // 处理压缩/解压缩操作
  const handleProcess = async () => {
    if (files.length === 0) {
      setError(operation === 'compress-folder' ? '请选择一个文件夹' : '请选择一个文件')
      return
    }

    setIsProcessing(true)
    setProgress(0)
    setProcessingStatus('')
    setError(null)
    setResult(null)

    try {
      // 创建FormData
      const formData = new FormData()
      
      if (operation === 'compress-folder') {
        // 对于文件夹压缩，需要获取所有文件
        files.forEach((file) => {
          // 使用 webkitRelativePath 获取文件的相对路径
          const relativePath = file.webkitRelativePath || file.name
          formData.append('files', file, relativePath)
        })
        formData.append('level', compressionLevel.toString())
        formData.append('threads', threads.toString())
      } else if (operation === 'decompress-folder') {
        // 对于文件夹解压缩，需要上传单个压缩包文件
        formData.append('file', files[0])
      } else {
        // 对于单个文件操作，使用第一个文件
        formData.append('file', files[0])
        if (operation === 'compress') {
          formData.append('level', compressionLevel.toString())
          formData.append('threads', threads.toString())
        }
      }

      // 发送请求到后端
      const response = await new Promise<Response>((resolve, reject) => {
        const xhr = new XMLHttpRequest()
        
        // 监听上传进度
        xhr.upload.addEventListener('progress', (event) => {
          if (event.lengthComputable) {
            const progress = Math.round((event.loaded / event.total) * 100)
            setProgress(progress)
            if (progress === 100) {
              setProcessingStatus('处理中...')
            }
          }
        })
        
        // 监听错误
        xhr.addEventListener('error', () => {
          setProcessingStatus('')
          reject(new Error('网络错误，上传失败'))
        })
        
        // 监听完成
        xhr.addEventListener('load', () => {
          if (xhr.status >= 200 && xhr.status < 300) {
            // 创建一个 Response 对象
            const response = new Response(xhr.response, {
              status: xhr.status,
              statusText: xhr.statusText,
              headers: new Headers(xhr.getAllResponseHeaders().split('\r\n').filter(Boolean).map(header => {
                const parts = header.split(': ');
                return [parts[0], parts.slice(1).join(': ')];
              }))
            })
            resolve(response)
          } else {
            setProcessingStatus('')
            reject(new Error(`请求失败: ${xhr.status} ${xhr.statusText}`))
          }
        })
        
        // 发送请求
        xhr.open('POST', `/api/${operation}`)
        xhr.send(formData)
      })

      if (!response.ok) {
        const errorData = await response.json()
        throw new Error(errorData.error || `操作失败: ${response.status}`)
      }

      // 获取响应头信息
      const originalSize = parseInt(response.headers.get('X-Original-Size') || '0')
      const processedSize = parseInt(response.headers.get('X-Compressed-Size') || response.headers.get('X-Decompressed-Size') || '0')
      const contentDisposition = response.headers.get('Content-Disposition') || ''
      const filenameMatch = contentDisposition.match(/filename="([^"]+)"/)
      let extension = ''
      if (operation === 'compress') {
        extension = 'bin'
      } else if (operation === 'compress-folder') {
        extension = 'folzh'
      } else {
        extension = 'out'
      }
      const filename = filenameMatch ? filenameMatch[1] : `${files[0]?.name || 'compressed'}.${extension}`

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
      setProcessingStatus('')
    } catch (err) {
      setError(err instanceof Error ? err.message : '操作失败')
      setProgress(0)
      setProcessingStatus('')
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
    
    // 点击下载后释放 blob URL
    link.addEventListener('click', () => {
      // 使用 setTimeout 确保在下载开始后释放 URL
      setTimeout(() => {
        try {
          URL.revokeObjectURL(result.url)
          console.log('Blob URL 已释放')
        } catch (error) {
          console.error('释放 Blob URL 时出错:', error)
        }
      }, 100)
    })
    
    // 无论下载成功还是失败，都释放 blob URL
    link.addEventListener('error', () => {
      try {
        URL.revokeObjectURL(result.url)
        console.log('Blob URL 已释放（错误情况）')
      } catch (error) {
        console.error('释放 Blob URL 时出错:', error)
      }
    })
    
    link.click()
    document.body.removeChild(link)
  }

  // 处理重置
  const handleReset = () => {
    setFiles([])
    setOperation('compress')
    setCompressionLevel(6)
    setThreads(0)
    setProgress(0)
    setProcessingStatus('')
    setResult(null)
    setError(null)
    if (fileInputRef.current) {
      fileInputRef.current.value = ''
    }
    if (folderInputRef.current) {
      folderInputRef.current.value = ''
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
                <div style={{ display: 'flex', flexDirection: 'row', gap: '1rem', flexWrap: 'wrap' }}>
                  <button
                    className={`btn ${operation === 'compress' ? 'btn-primary' : 'btn-outline'}`}
                    style={{ flex: 1, minWidth: '120px' }}
                    onClick={() => setOperation('compress')}
                  >
                    压缩文件
                  </button>
                  <button
                    className={`btn ${operation === 'decompress' ? 'btn-secondary' : 'btn-outline'}`}
                    style={{ flex: 1, minWidth: '120px' }}
                    onClick={() => setOperation('decompress')}
                  >
                    解压缩文件
                  </button>
                  <button
                    className={`btn ${operation === 'compress-folder' ? 'btn-primary' : 'btn-outline'}`}
                    style={{ flex: 1, minWidth: '120px' }}
                    onClick={() => setOperation('compress-folder')}
                  >
                    压缩文件夹
                  </button>
                  <button
                    className={`btn ${operation === 'decompress-folder' ? 'btn-secondary' : 'btn-outline'}`}
                    style={{ flex: 1, minWidth: '120px' }}
                    onClick={() => setOperation('decompress-folder')}
                  >
                    解压缩文件夹
                  </button>
                </div>
              </div>
            </div>

            {/* 文件上传 */}
            <div className={`card mb-8`} style={{ border: isDragging ? '2px solid var(--primary)' : 'none' }}>
              <h2 style={{ fontSize: '1.25rem', fontWeight: '600', marginBottom: '1rem' }}>{operation === 'compress-folder' ? '文件夹上传' : '文件上传'}</h2>
              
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
                onDrop={(e) => {
                  if (operation === 'compress-folder') {
                    handleFolderDrop(e)
                  } else {
                    handleDrop(e)
                  }
                }}
                onClick={() => {
                  if (operation === 'compress-folder') {
                    folderInputRef.current?.click()
                  } else {
                    fileInputRef.current?.click()
                  }
                }}
              >
                <input
                  ref={fileInputRef}
                  type="file"
                  style={{ display: 'none' }}
                  onChange={handleFileChange}
                />
                {/* 使用类型断言设置 webkitdirectory 属性，以避免 TypeScript 类型错误 */}
                <input
                  ref={folderInputRef}
                  type="file"
                  style={{ display: 'none' }}
                  onChange={handleFolderChange}
                />
                {files.length > 0 ? (
                  <div style={{ textAlign: 'left', maxWidth: '100%', overflow: 'auto' }}>
                    <div style={{ backgroundColor: '#dbeafe', padding: '0.75rem', borderRadius: '9999px', display: 'inline-block', marginBottom: '1rem' }}>
                      <svg xmlns="http://www.w3.org/2000/svg" width="40" height="40" fill="none" viewBox="0 0 24 24" stroke="currentColor" style={{ color: 'var(--primary)' }}>
                        <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M12 6.253v13m0-13C10.832 5.477 9.246 5 7.5 5S4.168 5.477 3 6.253v13C4.168 18.477 5.754 18 7.5 18s3.332.477 4.5 1.253m0-13C13.168 5.477 14.754 5 16.5 5c1.746 0 3.332.477 4.5 1.253v13C19.832 18.477 18.246 18 16.5 18c-1.746 0-3.332.477-4.5 1.253" />
                      </svg>
                    </div>
                    <div>
                      <p style={{ fontWeight: '500', marginBottom: '0.5rem' }}>
                        {operation === 'compress-folder' 
                          ? `已选择 ${files.length} 个文件` 
                          : `已选择 ${files.length} 个文件`}
                      </p>
                      <div style={{ maxHeight: '200px', overflowY: 'auto', border: '1px solid var(--gray-200)', borderRadius: '0.5rem', padding: '0.5rem' }}>
                        {files.slice(0, 10).map((file, index) => (
                          <div key={index} style={{ display: 'flex', justifyContent: 'space-between', padding: '0.25rem 0', borderBottom: '1px solid var(--gray-100)' }}>
                            <span style={{ fontSize: '0.875rem' }}>
                              {file.webkitRelativePath || file.name}
                            </span>
                            <span style={{ fontSize: '0.875rem', color: 'var(--gray-500)' }}>
                              {Math.round(file.size / 1024)} KB
                            </span>
                          </div>
                        ))}
                        {files.length > 10 && (
                          <div style={{ textAlign: 'center', padding: '0.5rem', fontSize: '0.875rem', color: 'var(--gray-500)' }}>
                            ... 还有 {files.length - 10} 个文件
                          </div>
                        )}
                      </div>
                    </div>
                  </div>
                ) : (
                  <>
                    <svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" fill="none" viewBox="0 0 24 24" stroke="currentColor" style={{ color: 'var(--gray-400)', margin: '0 auto 1rem' }}>
                      <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M7 16a4 4 0 01-.88-7.903A5 5 0 1115.9 6L16 6a5 5 0 011 9.9M15 13l-3-3m0 0l-3 3m3-3v12" />
                    </svg>
                    <p style={{ color: 'var(--gray-600)' }}>
                      {operation === 'compress-folder' ? '点击或拖放文件夹到此处' : '点击或拖放文件到此处'}
                    </p>
                    <p style={{ fontSize: '0.875rem', color: 'var(--gray-500)', marginTop: '0.5rem' }}>
                      {operation === 'compress-folder' 
                        ? '支持任意文件夹，会递归处理所有子文件和子文件夹' 
                        : '支持任意文件类型，最大 1GB'}
                    </p>
                    <p style={{ fontSize: '0.875rem', color: 'var(--gray-500)', marginTop: '0.25rem' }}>
                      {operation === 'compress-folder' 
                        ? '请直接选择文件夹，系统会自动处理其中的所有文件' 
                        : '请选择单个文件进行上传'}
                    </p>
                  </>
                )}
              </div>
            </div>

            {/* 参数设置 */}
            {(operation === 'compress' || operation === 'compress-folder') && (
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
                  disabled={files.length === 0 || isProcessing}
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
                    operation === 'compress' ? '开始压缩' : 
                    operation === 'decompress' ? '开始解压缩' :
                    operation === 'compress-folder' ? '开始压缩文件夹' : '开始解压缩文件夹'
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
                {processingStatus && (
                  <p style={{ textAlign: 'center', color: 'var(--primary)', marginTop: '0.5rem' }}>
                    {processingStatus}
                  </p>
                )}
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
                    <span>
                      原始文件:
                    </span>
                    <span>{operation === 'compress-folder' 
                      ? `共 ${files.length} 个文件` 
                      : files[0]?.name}
                  </span>
                  </div>
                  <div className="result-info">
                    <span>
                      原始大小:
                    </span>
                    <span>{Math.round(result.originalSize / 1024)} KB</span>
                  </div>
                  <div className="result-info">
                    <span>
                      {operation === 'compress' || operation === 'compress-folder' ? '压缩后大小:' : '解压缩后大小:'}
                    </span>
                    <span>{Math.round(result.processedSize / 1024)} KB</span>
                  </div>
                  {(operation === 'compress' || operation === 'compress-folder') && (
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
