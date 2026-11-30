# Analisis auxiliar del careo: distribucion de cotas y busqueda de desalineado.
#
#   python analisis/careo025/analiza.py tmp/careo025/jar_a.bin bloques_port.raw
import collections
import struct
import sys

W = H = 256
P = 64


def top(b, x, z):
    for y in range(P - 1, -1, -1):
        if b[(y * H + z) * W + x]:
            return y
    return -1


def main():
    ruta_jar = sys.argv[1] if len(sys.argv) > 1 else 'tmp/careo025/jar_a.bin'
    ruta_port = sys.argv[2] if len(sys.argv) > 2 else 'bloques_port.raw'
    crudo = open(ruta_jar, 'rb').read()
    assert crudo[:4] == b'J025', 'no parece un volcado de Dump025'
    w, h, p = struct.unpack('>iii', crudo[4:16])
    jar = crudo[24:]
    port = open(ruta_port, 'rb').read()
    assert len(jar) == len(port) == w * h * p

    tj = [[top(jar, x, z) for x in range(w)] for z in range(h)]
    tp = [[top(port, x, z) for x in range(w)] for z in range(h)]

    mj = sum(map(sum, tj)) / (w * h)
    mp = sum(map(sum, tp)) / (w * h)
    print('cota media jar %.2f  port %.2f' % (mj, mp))
    print('histograma jar ', sorted(collections.Counter(sum(tj, [])).items()))
    print('histograma port', sorted(collections.Counter(sum(tp, [])).items()))

    # Si el arnes comparase desplazado, algun desplazamiento mejoraria mucho.
    mejor = []
    for dz in range(-8, 9):
        for dx in range(-8, 9):
            eq = 0
            for z in range(8, h - 8):
                for x in range(8, w - 8):
                    if tp[z][x] == tj[z + dz][x + dx]:
                        eq += 1
            mejor.append((eq, dx, dz))
    mejor.sort(reverse=True)
    print('mejores desplazamientos (iguales, dx, dz):', mejor[:5])
    print('sin desplazar (iguales):', [m for m in mejor if m[1] == 0 and m[2] == 0])

    # Agua en cada lado, por capa.
    for nombre, b in (('jar', jar), ('port', port)):
        capas = collections.Counter()
        for i, v in enumerate(b):
            if v in (8, 9):
                capas[i // (w * h)] += 1
        print(nombre, 'agua por capa:', sorted(capas.items())[:8], '...')


if __name__ == '__main__':
    main()
