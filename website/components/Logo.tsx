export default function Logo({
  size = 32,
  text = true,
  compact = false,
}: {
  size?: number
  text?: boolean
  compact?: boolean
}) {
  return (
    <span className="inline-flex items-center gap-2">
      <img src="/logo-mark.png" width={size} height={size} alt={text ? '' : 'Python Anything'} className="shrink-0" />
      {text && (
        <span
          className={`font-display text-[19px] font-semibold leading-none tracking-[-0.01em] text-fg ${compact ? 'max-[370px]:hidden' : ''}`}
        >
          <span className="text-rust">Python</span> Anything
        </span>
      )}
    </span>
  )
}
