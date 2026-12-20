import * as fabric from 'fabric'

export const anchorsToSvgPath = (anchors, closed = false) => {
  if (!anchors?.length) return ''

  const parts = [`M ${anchors[0].x.toFixed(2)} ${anchors[0].y.toFixed(2)}`]
  for (let i = 1; i < anchors.length; i++) {
    const prev = anchors[i - 1]
    const curr = anchors[i]
    if (prev.handleOut || curr.handleIn) {
      const cp1 = prev.handleOut
        ? { x: prev.x + prev.handleOut.dx, y: prev.y + prev.handleOut.dy }
        : { x: prev.x, y: prev.y }
      const cp2 = curr.handleIn
        ? { x: curr.x + curr.handleIn.dx, y: curr.y + curr.handleIn.dy }
        : { x: curr.x, y: curr.y }
      parts.push(
        `C ${cp1.x.toFixed(2)} ${cp1.y.toFixed(2)} ${cp2.x.toFixed(2)} ${cp2.y.toFixed(2)} ${curr.x.toFixed(2)} ${curr.y.toFixed(2)}`
      )
    } else {
      parts.push(`L ${curr.x.toFixed(2)} ${curr.y.toFixed(2)}`)
    }
  }

  if (closed && anchors.length > 2) {
    const last = anchors[anchors.length - 1]
    const first = anchors[0]
    if (last.handleOut || first.handleIn) {
      const cp1 = last.handleOut
        ? { x: last.x + last.handleOut.dx, y: last.y + last.handleOut.dy }
        : { x: last.x, y: last.y }
      const cp2 = first.handleIn
        ? { x: first.x + first.handleIn.dx, y: first.y + first.handleIn.dy }
        : { x: first.x, y: first.y }
      parts.push(
        `C ${cp1.x.toFixed(2)} ${cp1.y.toFixed(2)} ${cp2.x.toFixed(2)} ${cp2.y.toFixed(2)} ${first.x.toFixed(2)} ${first.y.toFixed(2)}`
      )
    }
    parts.push('Z')
  }

  return parts.join(' ')
}

export const createPolygonPoints = (sides = 6, rx = 50, ry = 50) => {
  const count = Math.max(3, Math.round(sides))
  const points = []
  for (let i = 0; i < count; i++) {
    const angle = (i * 2 * Math.PI) / count - Math.PI / 2
    points.push({
      x: Math.cos(angle) * rx,
      y: Math.sin(angle) * ry
    })
  }
  return points
}

export const createStarPoints = (spikes = 5, rx = 50, ry = 50, innerRatio = 0.45) => {
  const count = Math.max(3, Math.round(spikes)) * 2
  const points = []
  for (let i = 0; i < count; i++) {
    const angle = (i * Math.PI) / (count / 2) - Math.PI / 2
    const ratio = i % 2 === 0 ? 1 : innerRatio
    points.push({
      x: Math.cos(angle) * rx * ratio,
      y: Math.sin(angle) * ry * ratio
    })
  }
  return points
}

const transformLocalToCanvas = (object, x, y) => {
  const matrix = object.calcTransformMatrix()
  return fabric.util.transformPoint(new fabric.Point(x, y), matrix)
}

export const objectToPathString = (object) => {
  if (!object) return null
  const type = object.type?.toLowerCase?.() || ''

  if (type === 'rect') {
    const w = object.width || 0
    const h = object.height || 0
    const hw = w / 2
    const hh = h / 2
    const rx = Math.min(object.rx || 0, hw)
    const ry = Math.min(object.ry || 0, hh)
    const k = 0.5522847498

    const pts = (lx, ly) => transformLocalToCanvas(object, lx, ly)

    if (rx <= 0 || ry <= 0) {
      const p1 = pts(-hw, -hh)
      const p2 = pts(hw, -hh)
      const p3 = pts(hw, hh)
      const p4 = pts(-hw, hh)
      return `M ${p1.x} ${p1.y} L ${p2.x} ${p2.y} L ${p3.x} ${p3.y} L ${p4.x} ${p4.y} Z`
    }

    const ox = rx * k
    const oy = ry * k
    const c = (x1, y1, x2, y2, x, y) => {
      const p1 = pts(x1, y1)
      const p2 = pts(x2, y2)
      const p3 = pts(x, y)
      return `C ${p1.x} ${p1.y} ${p2.x} ${p2.y} ${p3.x} ${p3.y}`
    }
    const l = (x, y) => {
      const p = pts(x, y)
      return `L ${p.x} ${p.y}`
    }
    const start = pts(-hw + rx, -hh)
    return [
      `M ${start.x} ${start.y}`,
      l(hw - rx, -hh),
      c(hw - rx + ox, -hh, hw, -hh + ry - oy, hw, -hh + ry),
      l(hw, hh - ry),
      c(hw, hh - ry + oy, hw - rx + ox, hh, hw - rx, hh),
      l(-hw + rx, hh),
      c(-hw + rx - ox, hh, -hw, hh - ry + oy, -hw, hh - ry),
      l(-hw, -hh + ry),
      c(-hw, -hh + ry - oy, -hw + rx - ox, -hh, -hw + rx, -hh),
      'Z'
    ].join(' ')
  }

  if (type === 'circle' || type === 'ellipse') {
    const rx = type === 'circle' ? object.radius || 0 : object.rx || 0
    const ry = type === 'circle' ? object.radius || 0 : object.ry || 0
    const k = 0.5522847498
    const ox = rx * k
    const oy = ry * k
    const pts = (lx, ly) => transformLocalToCanvas(object, lx, ly)
    const c = (x1, y1, x2, y2, x, y) => {
      const p1 = pts(x1, y1)
      const p2 = pts(x2, y2)
      const p3 = pts(x, y)
      return `C ${p1.x} ${p1.y} ${p2.x} ${p2.y} ${p3.x} ${p3.y}`
    }
    const top = pts(0, -ry)
    return [
      `M ${top.x} ${top.y}`,
      c(ox, -ry, rx, -oy, rx, 0),
      c(rx, oy, ox, ry, 0, ry),
      c(-ox, ry, -rx, oy, -rx, 0),
      c(-rx, -oy, -ox, -ry, 0, -ry),
      'Z'
    ].join(' ')
  }

  if (type === 'polygon' || type === 'polyline') {
    const points = object.points || []
    if (!points.length) return null
    const offset = object.pathOffset || { x: 0, y: 0 }
    const cmds = points.map((pt, index) => {
      const canvasPt = transformLocalToCanvas(object, pt.x - offset.x, pt.y - offset.y)
      return `${index === 0 ? 'M' : 'L'} ${canvasPt.x} ${canvasPt.y}`
    })
    if (type === 'polygon') cmds.push('Z')
    return cmds.join(' ')
  }

  if (type === 'line') {
    const coords = object.calcLinePoints()
    const p1 = transformLocalToCanvas(object, coords.x1, coords.y1)
    const p2 = transformLocalToCanvas(object, coords.x2, coords.y2)
    return `M ${p1.x} ${p1.y} L ${p2.x} ${p2.y}`
  }

  if (type === 'triangle') {
    const hw = (object.width || 0) / 2
    const hh = (object.height || 0) / 2
    const p1 = transformLocalToCanvas(object, 0, -hh)
    const p2 = transformLocalToCanvas(object, hw, hh)
    const p3 = transformLocalToCanvas(object, -hw, hh)
    return `M ${p1.x} ${p1.y} L ${p2.x} ${p2.y} L ${p3.x} ${p3.y} Z`
  }

  return null
}

const pathCoordToCanvas = (pathObject, px, py) => {
  const offset = pathObject.pathOffset || { x: 0, y: 0 }
  return transformLocalToCanvas(pathObject, px - offset.x, py - offset.y)
}

const canvasToPathCoord = (pathObject, cx, cy) => {
  const inv = fabric.util.invertTransform(pathObject.calcTransformMatrix())
  const local = fabric.util.transformPoint(new fabric.Point(cx, cy), inv)
  const offset = pathObject.pathOffset || { x: 0, y: 0 }
  return {
    x: local.x + offset.x,
    y: local.y + offset.y
  }
}

export const extractEditableNodes = (pathObject) => {
  if (!pathObject || !Array.isArray(pathObject.path)) return []
  const nodes = []
  const cmds = pathObject.path

  cmds.forEach((cmd, cmdIndex) => {
    const op = cmd[0]
    if (op === 'M' || op === 'L') {
      const anchor = pathCoordToCanvas(pathObject, cmd[1], cmd[2])
      nodes.push({
        cmdIndex,
        op,
        anchor: { x: anchor.x, y: anchor.y, xIdx: 1, yIdx: 2 },
        cp1: null,
        cp2: null
      })
    } else if (op === 'Q') {
      const cp1 = pathCoordToCanvas(pathObject, cmd[1], cmd[2])
      const anchor = pathCoordToCanvas(pathObject, cmd[3], cmd[4])
      nodes.push({
        cmdIndex,
        op,
        anchor: { x: anchor.x, y: anchor.y, xIdx: 3, yIdx: 4 },
        cp1: { x: cp1.x, y: cp1.y, xIdx: 1, yIdx: 2 },
        cp2: null
      })
    } else if (op === 'C') {
      const cp1 = pathCoordToCanvas(pathObject, cmd[1], cmd[2])
      const cp2 = pathCoordToCanvas(pathObject, cmd[3], cmd[4])
      const anchor = pathCoordToCanvas(pathObject, cmd[5], cmd[6])
      nodes.push({
        cmdIndex,
        op,
        anchor: { x: anchor.x, y: anchor.y, xIdx: 5, yIdx: 6 },
        cp1: { x: cp1.x, y: cp1.y, xIdx: 1, yIdx: 2 },
        cp2: { x: cp2.x, y: cp2.y, xIdx: 3, yIdx: 4 }
      })
    }
  })

  return nodes
}

export const moveEditableNode = (pathObject, hitTarget, canvasX, canvasY) => {
  if (!pathObject || !hitTarget || !Array.isArray(pathObject.path)) return
  const cmd = pathObject.path[hitTarget.cmdIndex]
  if (!cmd) return

  const next = canvasToPathCoord(pathObject, canvasX, canvasY)
  if (hitTarget.kind === 'anchor') {
    const prevX = cmd[hitTarget.xIdx]
    const prevY = cmd[hitTarget.yIdx]
    const dx = next.x - prevX
    const dy = next.y - prevY
    cmd[hitTarget.xIdx] = next.x
    cmd[hitTarget.yIdx] = next.y

    if (cmd[0] === 'C') {
      cmd[3] += dx
      cmd[4] += dy
    } else if (cmd[0] === 'Q') {
      cmd[1] += dx
      cmd[2] += dy
    }
    const nextCmd = pathObject.path[hitTarget.cmdIndex + 1]
    if (nextCmd && (nextCmd[0] === 'C' || nextCmd[0] === 'Q')) {
      nextCmd[1] += dx
      nextCmd[2] += dy
    }
  } else {
    cmd[hitTarget.xIdx] = next.x
    cmd[hitTarget.yIdx] = next.y
  }

  pathObject.setBoundingBox(true)
  pathObject.set({ dirty: true })
  pathObject.setCoords()
}

export const deleteEditableNode = (pathObject, cmdIndex) => {
  if (!pathObject || !Array.isArray(pathObject.path)) return false
  const pointCount = pathObject.path.filter((c) => c[0] !== 'Z' && c[0] !== 'z').length
  if (pointCount <= 2) return false
  if (cmdIndex < 0 || cmdIndex >= pathObject.path.length) return false

  const removed = pathObject.path[cmdIndex]
  if (!removed || removed[0] === 'Z' || removed[0] === 'z') return false

  pathObject.path.splice(cmdIndex, 1)
  if (cmdIndex === 0 && pathObject.path[0] && pathObject.path[0][0] !== 'M') {
    const first = pathObject.path[0]
    const x = first[first.length - 2]
    const y = first[first.length - 1]
    pathObject.path[0] = ['M', x, y]
  }

  pathObject.setBoundingBox(true)
  pathObject.set({ dirty: true })
  pathObject.setCoords()
  return true
}

export const hitTestNodeEditor = (nodes, canvasX, canvasY, tolerance = 8) => {
  if (!nodes?.length) return null
  const sqTol = tolerance * tolerance

  for (let i = nodes.length - 1; i >= 0; i--) {
    const node = nodes[i]
    if (node.cp1) {
      const dx = canvasX - node.cp1.x
      const dy = canvasY - node.cp1.y
      if (dx * dx + dy * dy <= sqTol) {
        return { nodeIndex: i, cmdIndex: node.cmdIndex, kind: 'cp1', xIdx: node.cp1.xIdx, yIdx: node.cp1.yIdx }
      }
    }
    if (node.cp2) {
      const dx = canvasX - node.cp2.x
      const dy = canvasY - node.cp2.y
      if (dx * dx + dy * dy <= sqTol) {
        return { nodeIndex: i, cmdIndex: node.cmdIndex, kind: 'cp2', xIdx: node.cp2.xIdx, yIdx: node.cp2.yIdx }
      }
    }
  }

  for (let i = nodes.length - 1; i >= 0; i--) {
    const node = nodes[i]
    const dx = canvasX - node.anchor.x
    const dy = canvasY - node.anchor.y
    if (dx * dx + dy * dy <= sqTol) {
      return {
        nodeIndex: i,
        cmdIndex: node.cmdIndex,
        kind: 'anchor',
        xIdx: node.anchor.xIdx,
        yIdx: node.anchor.yIdx
      }
    }
  }

  return null
}

export const drawPenOverlay = (ctx, anchors, pointer, isHoveringFirst = false) => {
  if (!ctx || !anchors?.length) return
  ctx.save()
  ctx.lineWidth = 1.5
  ctx.strokeStyle = '#a250ff'
  ctx.fillStyle = '#ffffff'

  ctx.beginPath()
  ctx.moveTo(anchors[0].x, anchors[0].y)
  for (let i = 1; i < anchors.length; i++) {
    const prev = anchors[i - 1]
    const curr = anchors[i]
    if (prev.handleOut || curr.handleIn) {
      const cp1 = prev.handleOut
        ? { x: prev.x + prev.handleOut.dx, y: prev.y + prev.handleOut.dy }
        : { x: prev.x, y: prev.y }
      const cp2 = curr.handleIn
        ? { x: curr.x + curr.handleIn.dx, y: curr.y + curr.handleIn.dy }
        : { x: curr.x, y: curr.y }
      ctx.bezierCurveTo(cp1.x, cp1.y, cp2.x, cp2.y, curr.x, curr.y)
    } else {
      ctx.lineTo(curr.x, curr.y)
    }
  }
  ctx.stroke()

  if (pointer) {
    const last = anchors[anchors.length - 1]
    ctx.save()
    ctx.setLineDash([4, 4])
    ctx.strokeStyle = 'rgba(193, 140, 255, 0.8)'
    ctx.beginPath()
    ctx.moveTo(last.x, last.y)
    if (last.handleOut) {
      ctx.quadraticCurveTo(
        last.x + last.handleOut.dx,
        last.y + last.handleOut.dy,
        pointer.x,
        pointer.y
      )
    } else {
      ctx.lineTo(pointer.x, pointer.y)
    }
    ctx.stroke()
    ctx.restore()
  }

  anchors.forEach((anchor, index) => {
    if (anchor.handleIn) {
      const hx = anchor.x + anchor.handleIn.dx
      const hy = anchor.y + anchor.handleIn.dy
      ctx.strokeStyle = '#c18cff'
      ctx.beginPath()
      ctx.moveTo(anchor.x, anchor.y)
      ctx.lineTo(hx, hy)
      ctx.stroke()
      ctx.fillStyle = '#c18cff'
      ctx.beginPath()
      ctx.arc(hx, hy, 3.5, 0, Math.PI * 2)
      ctx.fill()
    }
    if (anchor.handleOut) {
      const hx = anchor.x + anchor.handleOut.dx
      const hy = anchor.y + anchor.handleOut.dy
      ctx.strokeStyle = '#c18cff'
      ctx.beginPath()
      ctx.moveTo(anchor.x, anchor.y)
      ctx.lineTo(hx, hy)
      ctx.stroke()
      ctx.fillStyle = '#c18cff'
      ctx.beginPath()
      ctx.arc(hx, hy, 3.5, 0, Math.PI * 2)
      ctx.fill()
    }

    const isFirst = index === 0
    const radius = isFirst && isHoveringFirst ? 6 : 4
    ctx.fillStyle = isFirst && isHoveringFirst ? '#a250ff' : '#ffffff'
    ctx.strokeStyle = '#a250ff'
    ctx.beginPath()
    ctx.rect(anchor.x - radius, anchor.y - radius, radius * 2, radius * 2)
    ctx.fill()
    ctx.stroke()
  })

  ctx.restore()
}

export const drawNodeEditorOverlay = (ctx, nodes, activeNodeIndex = -1) => {
  if (!ctx || !nodes?.length) return
  ctx.save()
  ctx.lineWidth = 1.5

  for (let i = 0; i < nodes.length; i++) {
    const node = nodes[i]
    const prevAnchor = i > 0 ? nodes[i - 1].anchor : null

    if (node.cp1 && prevAnchor) {
      ctx.strokeStyle = 'rgba(193, 140, 255, 0.75)'
      ctx.beginPath()
      ctx.moveTo(prevAnchor.x, prevAnchor.y)
      ctx.lineTo(node.cp1.x, node.cp1.y)
      ctx.stroke()
      ctx.fillStyle = '#c18cff'
      ctx.beginPath()
      ctx.arc(node.cp1.x, node.cp1.y, 4, 0, Math.PI * 2)
      ctx.fill()
    }
    if (node.cp2) {
      ctx.strokeStyle = 'rgba(193, 140, 255, 0.75)'
      ctx.beginPath()
      ctx.moveTo(node.anchor.x, node.anchor.y)
      ctx.lineTo(node.cp2.x, node.cp2.y)
      ctx.stroke()
      ctx.fillStyle = '#c18cff'
      ctx.beginPath()
      ctx.arc(node.cp2.x, node.cp2.y, 4, 0, Math.PI * 2)
      ctx.fill()
    }
  }

  nodes.forEach((node, index) => {
    const isActive = index === activeNodeIndex
    const size = isActive ? 5 : 4
    ctx.fillStyle = isActive ? '#a250ff' : '#ffffff'
    ctx.strokeStyle = isActive ? '#ffffff' : '#a250ff'
    ctx.beginPath()
    ctx.rect(node.anchor.x - size, node.anchor.y - size, size * 2, size * 2)
    ctx.fill()
    ctx.stroke()
  })

  ctx.restore()
}
