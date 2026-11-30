import bpy
import math
import os
import random
from mathutils import Vector

bpy.ops.object.select_all(action='SELECT')
bpy.ops.object.delete(use_global=False)
random.seed(17)
out = os.path.abspath('output')
model = bpy.data.collections.new('Leaf Sprout')
bpy.context.scene.collection.children.link(model)
studio = bpy.data.collections.new('Studio')
bpy.context.scene.collection.children.link(studio)

def tint(hex_color):
    rgb = [int(hex_color[i:i+2], 16) / 255 for i in (0, 2, 4)]
    return tuple((v / 12.92 if v <= .04045 else ((v + .055) / 1.055) ** 2.4) for v in rgb)

def material(name, hue, roughness=.28, coat=.18):
    m = bpy.data.materials.new(name)
    m.diffuse_color = (*tint(hue), 1)
    m.use_nodes = True
    shader = m.node_tree.nodes.get('Principled BSDF')
    shader.inputs['Base Color'].default_value = m.diffuse_color
    shader.inputs['Roughness'].default_value = roughness
    shader.inputs['Coat Weight'].default_value = coat
    shader.inputs['Coat Roughness'].default_value = .24
    return m

tan = [material(name, color) for name, color in [
    ('Warm tan ABS', 'BD9D64'), ('Sand ABS', 'C9AE78'),
    ('Khaki ABS', 'AB905F'), ('Light tan ABS', 'D1B984'),
    ('Dark tan ABS', 'A0875C')]]
joint = material('Brick joints', '8F754D', .38)
deep = material('Pine green ABS', '21492A')
middle = material('Fern green ABS', '386B36')
moss = material('Moss green ABS', '578742')
leaf_light = material('Leaf green ABS', '68944A')
vein = material('Raised leaf veins', '719B51', .34)
ink = material('Dark green facial tiles', '172B1C')
cream = material('Pale tan nose tile', 'DFC991')
floor_mat = material('Warm ivory studio surface', 'DEE4D8', .75, 0)

def move_to(obj, collection):
    for group in list(obj.users_collection):
        group.objects.unlink(obj)
    collection.objects.link(obj)
    return obj

def mesh_object(name, verts, faces, mat, collection=model):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    mesh.update()
    obj = bpy.data.objects.new(name, mesh)
    collection.objects.link(obj)
    obj.data.materials.append(mat)
    return obj

def soften(obj, width):
    bevel = obj.modifiers.new('Molded edges', 'BEVEL')
    bevel.width = width
    bevel.segments = 3
    normals = obj.modifiers.new('Weighted surface normals', 'WEIGHTED_NORMAL')
    normals.keep_sharp = True

def xz(point):
    return ((point[0] - 150) / 25, (282 - point[1]) / 25)

def polygon_prism(name, polygon, front, rear, mat, bevel=.035):
    profile = [xz(p) for p in polygon]
    signed = sum(a[0]*b[1]-b[0]*a[1] for a,b in zip(profile,profile[1:]+profile[:1]))
    if signed < 0:
        profile.reverse()
    n = len(profile)
    verts = [(x, y, z) for y in (front, rear) for x,z in profile]
    faces = [tuple(range(n)), tuple(reversed(range(n, 2*n)))]
    faces += [(i,n+i,n+(i+1)%n,(i+1)%n) for i in range(n)]
    obj = mesh_object(name, verts, faces, mat)
    soften(obj, bevel)
    return obj

def clip(poly, axis, edge, keep_high):
    result = []
    if not poly:
        return result
    def inside(p):
        return p[axis] >= edge if keep_high else p[axis] <= edge
    for a,b in zip(poly[-1:] + poly[:-1], poly):
        if inside(a) != inside(b):
            t = (edge - a[axis]) / (b[axis] - a[axis])
            result.append(tuple(a[i] + t*(b[i]-a[i]) for i in (0,1)))
        if inside(b):
            result.append(b)
    return result

def crop(poly, left, top, right, bottom):
    for axis, edge, high in [(0,left,True), (0,right,False), (1,top,True), (1,bottom,False)]:
        poly = clip(poly, axis, edge, high)
    clean = []
    for p in poly:
        if not clean or math.dist(p, clean[-1]) > .001:
            clean.append(p)
    if len(clean) > 1 and math.dist(clean[0], clean[-1]) < .001:
        clean.pop()
    return clean

def area(poly):
    return abs(sum(a[0]*b[1]-b[0]*a[1] for a,b in zip(poly,poly[1:]+poly[:1]))) / 2

def courses(name, outline, front, rear, pitch=15, span=34, base=0, coloring=None):
    max_y = max(p[1] for p in outline)
    min_y = min(p[1] for p in outline)
    for row in range(math.floor((min_y-base)/pitch),math.ceil((max_y-base)/pitch)):
        top = base + row*pitch
        bottom = top+pitch
        center = int(span * .50) if row % 2 else 0
        for col in range(-6,7):
            left = 150 + col*span + center
            right = left+span
            piece = crop(outline, left+.38, top+.38, right-.38, bottom-.38)
            if len(piece) < 3 or area(piece) < 10:
                continue
            part = mat_pick(name, row, col) if coloring is None else coloring
            y1 = front + random.uniform(-.026,.025)
            y2 = rear + random.uniform(-.022,.02)
            polygon_prism(f'{name} brick {row+15:02d}.{col+7:02d}', piece, y1, y2, part)

def mat_pick(name, row, col):
    if 'Torso' in name and col in (-1,0):
        return random.choice([tan[1],tan[1],tan[3],tan[0]])
    return random.choice([tan[0],tan[0],tan[1],tan[2],tan[3]])

def inset(profile, scale=.95):
    cx = sum(p[0] for p in profile)/len(profile)
    cy = sum(p[1] for p in profile)/len(profile)
    return [(cx+(x-cx)*scale,cy+(y-cy)*scale) for x,y in profile]

# The back and sides are built up in staggered courses from the same profiles.
torso = [(113,118),(129,111),(165,112),(183,131),(190,157),
         (190,198),(188,222),(185,243),(178,254),(159,258),
         (138,257),(122,250),(115,238),(112,216),(111,187),(112,153)]
arm_l = [(118,192),(106,194),(92,190),(74,182),(73,185),(77,194),
         (89,207),(104,217),(119,222)]
arm_r = [(183,194),(196,195),(213,191),(228,183),(229,185),(223,197),
         (211,209),(195,220),(181,224)]
foot_l = [(113,229),(135,232),(145,249),(136,260),(128,278),
          (124,274),(119,261),(115,246)]
foot_r = [(156,248),(169,232),(185,228),(186,250),(182,267),
          (175,280),(171,277),(167,261)]
crown = [(90,59),(111,62),(130,68),(151,67),(172,62),(192,54),
         (205,43),(215,31),(210,52),(204,74),(201,99),(188,111),
         (160,117),(128,111),(108,95),(101,76)]
tips = [
    ([(82,50),(90,52),(111,63),(103,76),(93,64)], -.67, .76, tan[3]),
    ([(131,54),(135,56),(149,66),(146,71),(136,67)], -.55, .67, tan[1]),
    ([(192,59),(197,46),(199,28),(203,30),(205,36),(215,22),(220,19),
      (218,27),(214,42),(208,56),(205,69)], -.65, .74, tan[2]),
]
for name, outline, front, rear, base, span in [
    ('Left foot',foot_l,-.69,.78,9,28), ('Right foot',foot_r,-.73,.78,9,28),
    ('Left arm',arm_l,-.56,.69,3,29), ('Right arm',arm_r,-.54,.71,3,29),
    ('Crown',crown,-.81,.94,9,33), ('Torso',torso,-.96,1.09,9,35)
]:
    polygon_prism(name+' recessed core', inset(outline), front+.09, rear-.09, joint, .04)
    courses(name,outline,front,rear,base=base,span=span)
for i, (profile, front, rear, mat) in enumerate(tips, start=1):
    polygon_prism(f'Crown slope {i}', profile, front, rear, mat, .043)

def cylinder(name, loc, radius, height, mat, facing=False, bevel=.03):
    bpy.ops.mesh.primitive_cylinder_add(vertices=36, radius=radius, depth=height,
                                       end_fill_type='NGON', location=loc)
    obj = move_to(bpy.context.object, model)
    obj.name = name
    if facing:
        obj.rotation_euler.x = math.pi / 2
    obj.data.materials.append(mat)
    for p in obj.data.polygons:
        p.use_smooth = len(p.vertices) == 4
    soften(obj, bevel)
    return obj

# Exposed studs sit on top-facing ledges and on the rear mounting plates.
for i,(u,v,y,r) in enumerate([(115,162,.20,.18),(174,162,.30,.20),
    (103,193,.02,.16),(197,194,.06,.16),(111,62,.08,.16),(178,61,.21,.18),
    (116,193,-.03,.18),(186,193,.02,.15),(122,178,.72,.18),(178,178,.72,.18)]):
    x,z = xz((u,v))
    cylinder(f'Exposed brick stud {i+1}', (x,y,z+.05),r,.18,tan[1],bevel=.022)

def sample_path(start, segments, steps=12):
    current = Vector(start)
    result = [tuple(current)]
    for p1,p2,p3 in segments:
        a,b,c = map(Vector,(p1,p2,p3))
        for j in range(1,steps+1):
            t = j / steps
            q = 1 - t
            result.append(tuple(q**3*current + 3*q*q*t*a + 3*q*t*t*b + t**3*c))
        current = c
    if math.dist(result[-1], result[0]) < .001:
        result.pop()
    return result

def molded_leaf(name, outline, center, depth, top_mat):
    levels = [(0.90,.24),(0.98,.13),(1,.02),(.99,-.12),(.955,-.19),
              (.90,-.235),(.73,-.27),(.40,-.30),(.12,-.307)]
    n = len(outline)
    verts = []
    for scale, delta in levels:
        for u,v in outline:
            x,z = xz((center[0]+(u-center[0])*scale,center[1]+(v-center[1])*scale))
            verts.append((x,depth+delta,z))
    x,z = xz(center)
    verts += [(x,depth+levels[0][1],z),(x,depth+levels[-1][1],z)]
    faces = []
    mats = []
    for r in range(len(levels)-1):
        for i in range(n):
            next_i = (i+1)%n
            faces.append((r*n+i,r*n+next_i,(r+1)*n+next_i,(r+1)*n+i))
            mats.append(0 if r<3 else (1 if r<5 else 2))
    for i in range(n):
        next_i = (i+1)%n
        faces += [(len(verts)-2,next_i,i),
                  (len(verts)-1,(len(levels)-1)*n+i,(len(levels)-1)*n+next_i)]
        mats += [0,2]
    obj = mesh_object(name,verts,faces,deep)
    obj.data.materials.append(middle)
    obj.data.materials.append(top_mat)
    for face,index in zip(obj.data.polygons,mats):
        face.material_index = index
        face.use_smooth = True
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.select_all(action='DESELECT')
    obj.select_set(True)
    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.mesh.select_all(action='SELECT')
    bpy.ops.mesh.normals_make_consistent(inside=False)
    bpy.ops.object.mode_set(mode='OBJECT')
    return obj

# Two upper lobes and two lower lobes, each a separate molded plate.
left = sample_path((150,118),[
    ((148,104),(140,87),(123,80)), ((107,72),(87,76),(78,89)),
    ((70,101),(72,117),(82,128)), ((94,142),(112,140),(128,135)),
    ((138,132),(145,130),(150,118))])
right = sample_path((148,118),[
    ((153,99),(162,85),(180,80)),((198,75),(216,79),(222,94)),
    ((229,112),(220,130),(204,135)),((191,142),(170,136),(156,131)),
    ((151,128),(148,125),(148,118))])
lower_l = sample_path((149,126),[
    ((137,124),(122,127),(110,134)),((97,141),(95,152),(101,161)),
    ((106,169),(121,173),(131,168)),((143,165),(150,150),(151,139)),
    ((152,134),(150,130),(149,126))])
lower_r = sample_path((151,127),[
    ((162,125),(176,127),(190,133)),((203,140),(207,152),(200,161)),
    ((193,171),(181,173),(170,167)),((157,162),(152,152),(149,140)),
    ((148,134),(149,130),(151,127))])
leaves = {}
for name, outline, center, depth, color in [
    ('Lower left',lower_l,(123,148),-1.14,moss),
    ('Lower right',lower_r,(178,149),-1.16,moss),
    ('Upper left',left,(111,108),-1.24,leaf_light),
    ('Upper right',right,(186,107),-1.25,leaf_light)
]:
    leaves[name] = molded_leaf(name+' leaf plate',outline,center,depth,color)
for name,u,v,depth,radius,thickness in [
    ('Left upper leaf mount',123,104,-.91,.46,.43),
    ('Right upper leaf mount',178,103,-.91,.46,.43),
    ('Central face mount',149,127,-.99,.49,.50)
]:
    x,z = xz((u,v))
    cylinder(name,(x,depth,z),radius,thickness,deep,True,.025)
bpy.context.view_layer.update()

def leaf_surface(leaf, x, z, default):
    if leaf is None:
        return default
    hit, position, _, _ = leaf.ray_cast(Vector((x,-3,z)),Vector((0,1,0)))
    return position.y - .014 if hit else default

def line(name, start, segments, depth, mat, radius, radius_ends=.22, leaf=None):
    points = sample_path(start,segments,steps=14)
    cu = bpy.data.curves.new(name,'CURVE')
    cu.dimensions = '3D'
    cu.resolution_u = 1
    cu.bevel_depth = radius
    cu.bevel_resolution = 4
    cu.use_fill_caps = True
    spline = cu.splines.new('POLY')
    spline.points.add(len(points)-1)
    for i,(point, uv) in enumerate(zip(spline.points,points)):
        x,z = xz(uv)
        t = i/(len(points)-1)
        point.co = (x,leaf_surface(leaf,x,z,depth),z,1)
        point.radius = radius_ends+(1-radius_ends)*math.sin(math.pi*t)**.62
    ob = bpy.data.objects.new(name,cu)
    model.objects.link(ob)
    ob.data.materials.append(mat)

def stud(name, u, v, depth, diameter, mat, leaf=None):
    x,z = xz((u,v))
    cylinder(name,(x,leaf_surface(leaf,x,z,depth),z),diameter/2,.13,mat,True,.027)

for name, start, segments, branches, depth in [
 ('Upper left', (142,123), [((127,112),(113,99),(91,92))], [
   ((119,104),[((117,99),(117,93),(115,86))]), ((108,98),[((101,101),(94,105),(87,106))]),
   ((130,113),[((130,103),(131,98),(128,94))]), ((133,116),[((120,122),(112,126),(103,129))])], -1.525),
 ('Upper right', (157,124), [((169,113),(187,103),(212,94))], [
   ((181,107),[((180,102),(184,94),(189,87))]), ((197,101),[((203,105),(210,107),(216,106))]),
   ((167,115),[((166,107),(169,99),(172,96))]), ((172,112),[((178,120),(189,125),(198,128))])], -1.535),
 ('Lower left', (143,136), [((133,141),(126,152),(110,158))], [
   ((130,145),[((126,141),(120,140),(114,140))]), ((123,151),[((124,155),(122,159),(120,163))])], -1.415),
 ('Lower right', (157,136), [((169,142),(176,153),(192,158))], [
   ((171,146),[((177,141),(183,139),(189,141))]), ((177,151),[((176,157),(180,161),(183,163))])], -1.435)
]:
    line(name+' raised midrib',start,segments,depth,vein,.052,leaf=leaves[name])
    for i,(begin,curve) in enumerate(branches,start=1):
        line(name+f' raised vein {i}',begin,curve,depth,vein,.036,leaf=leaves[name])

for name,u,v,d in [('Upper left',102,96,-1.52),('Upper right',198,95,-1.53),
                   ('Lower left',113,149,-1.43),('Lower right',188,150,-1.44)]:
    stud(name+' molded stud', u,v,d,.29,moss,leaf=leaves[name])

line('Left closed eye',(92,110),[((101,115),(114,114),(125,105))],-1.59,ink,.105,leaf=leaves['Upper left'])
line('Right closed eye',(169,104),[((177,113),(188,115),(199,111))],-1.61,ink,.105,leaf=leaves['Upper right'])
line('Smile',(136,132),[((143,137),(154,138),(163,130))],-1.62,ink,.064)
stud('Nose socket',149.5,121.8,-1.60,.67,deep)
stud('Round tan nose tile',149.5,121.8,-1.718,.53,cream)

# Export the model separately from the preview lights and backdrop.
bpy.ops.object.select_all(action='DESELECT')
for obj in model.objects:
    obj.select_set(True)
bpy.context.view_layer.objects.active = next(iter(model.objects))
bpy.ops.export_scene.gltf(filepath=os.path.join(out,'leaf-sprout.glb'),export_format='GLB',
                          use_selection=True,export_yup=True,export_materials='EXPORT')

def aim(obj, target):
    obj.rotation_euler = (Vector(target) - obj.location).to_track_quat('-Z','Y').to_euler()

def area_light(name, pos, target, energy, size, color):
    data = bpy.data.lights.new(name,'AREA')
    obj = bpy.data.objects.new(name,data)
    studio.objects.link(obj)
    obj.location = pos
    aim(obj,target)
    data.energy = energy
    data.shape = 'DISK'
    data.size = size
    data.color = color

mesh_object('Studio floor',[(-200,-200,.075),(200,-200,.075),(200,200,.075),(-200,200,.075)],
            [(0,1,2,3)],floor_mat,studio)
scene = bpy.context.scene
scene.world.use_nodes = True
scene.world.node_tree.nodes.get('Background').inputs[0].default_value = (.55,.62,.56,1)
scene.world.node_tree.nodes.get('Background').inputs[1].default_value = .38
area_light('Large softbox',(-7,-10,16),(0,0,6),1700,8,(1.0,.89,.73))
area_light('Front fill',(6,-8,9),(0,0,6),850,7,(.78,.9,1))
area_light('Back rim',(4,6,14),(0,0,6),2200,6,(1,.94,.82))
area_light('Overhead',(-3,3,17),(0,0,6),550,7,(.84,1,.86))
camera = bpy.data.objects.new('Front three-quarter',bpy.data.cameras.new('Front three-quarter'))
studio.objects.link(camera)
camera.location = (8.2,-27,13.6)
aim(camera,(0,0,5.16))
camera.data.type = 'ORTHO'
camera.data.ortho_scale = 12.7
scene.camera = camera
scene.render.engine = 'CYCLES'
scene.cycles.samples = 96
scene.cycles.use_denoising = False
scene.render.resolution_x = 1000
scene.render.resolution_y = 1150
scene.render.resolution_percentage = 100
scene.view_settings.view_transform = 'AgX'
scene.view_settings.look = 'AgX - Medium High Contrast'
scene.render.image_settings.file_format = 'PNG'
scene.render.filepath = os.path.join(out,'leaf-sprout-preview.png')
bpy.ops.render.render(write_still=True)
